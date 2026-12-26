use super::*;
use crate::online;
use sha2::{Digest, Sha256};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::{
    io::{self, Write},
    path::Path,
    process::Command,
};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const OLD: &str = "D622904E8AA5FD25014698A0519F89831A1ABA98DE7107AB23D301CB9E2BFCA0";
fn fail(msg: &str) -> io::Error {
    io::Error::other(msg)
}
pub(crate) fn numbers(s: &str) -> Option<[u32; 3]> {
    let p = s
        .split('.')
        .map(|x| {
            if x.is_empty()
                || !x.bytes().all(|c| c.is_ascii_digit())
                || x.len() > 1 && x.starts_with('0')
            {
                None
            } else {
                x.parse::<u32>().ok()
            }
        })
        .collect::<Option<Vec<_>>>()?;
    p.try_into().ok()
}
/// The version resource written by build.rs must match the release tag.
pub(crate) fn has_version(data: &[u8], v: &str) -> bool {
    let Some([major, minor, patch]) = numbers(v) else {
        return false;
    };
    let mut mark = vec![0xbd, 0x04, 0xef, 0xfe, 0, 0, 1, 0];
    mark.extend((major << 16 | minor).to_le_bytes());
    mark.extend((patch << 16).to_le_bytes());
    data.starts_with(b"MZ") && data.windows(mark.len()).any(|w| w == mark)
}
pub(crate) fn sha256(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
/// A stored release is unchanged since it was saved and has the right version.
fn intact(file: &Path, v: &str) -> bool {
    let Ok(hash) = fs::read_to_string(file.with_file_name("sha256.txt")) else {
        return false;
    };
    fs::read(file).is_ok_and(|data| sha256(&data) == hash && has_version(&data, v))
}
pub fn atomic(file: &Path, data: &[u8]) -> io::Result<()> {
    let dir = file.parent().ok_or_else(|| fail("Не найдена папка"))?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".timor-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let result = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    let result = result.and_then(|_| fs::rename(&tmp, file));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn named(dir: &Path, v: &str) -> PathBuf {
    dir.join("Releases").join(v).join("Timor.exe")
}
fn date() -> String {
    unsafe {
        let mut t = zeroed();
        GetLocalTime(&mut t);
        format!(
            "{:04}-{:02}-{:02} {:02}.{:02}.{:02}.{:03}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
        )
    }
}
fn backup(dir: &Path, exe: &Path) -> io::Result<PathBuf> {
    let backups = dir.join("Backups");
    fs::create_dir_all(&backups)?;
    // Two copies can get the same timestamp: wait for the clock to move on.
    let mut tries = 0;
    let target = loop {
        let target = backups.join(format!("{} Timor {}", date(), VERSION));
        match fs::create_dir(&target) {
            Ok(()) => break target,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && tries < 100 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(e) => return Err(e),
        }
    };
    for name in ["desktop.json", "note.txt"] {
        let src = dir.join(name);
        if src.try_exists()? {
            fs::copy(src, target.join(name))?;
        }
    }
    let dst = target.join("Timor.exe");
    fs::copy(exe, &dst)?;
    if fs::read(exe)? != fs::read(&dst)? {
        return Err(fail("Копия программы повреждена"));
    }
    atomic(&target.join("version.txt"), VERSION.as_bytes())?;
    Ok(target)
}
fn restore(dir: &Path, checkpoint: &Path, data: &[u8], note: Option<&[u8]>) -> io::Result<()> {
    let _: Config = serde_json::from_slice(data)?;
    atomic(&dir.join("desktop.json"), data)?;
    if let Some(b) = note {
        if let Err(e) = atomic(&dir.join("note.txt"), b) {
            atomic(
                &dir.join("desktop.json"),
                &fs::read(checkpoint.join("desktop.json"))?,
            )?;
            return Err(e);
        }
    }
    Ok(())
}
fn latest(dir: &Path, other: bool) -> Option<PathBuf> {
    let mut entries: Vec<_> = fs::read_dir(dir.join("Backups"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    entries
        .into_iter()
        .rev()
        .find(|p| fs::read_to_string(p.join("version.txt")).is_ok_and(|v| !other || v != VERSION))
}
fn bundled(file: &Path, v: &str) -> bool {
    if v == "0.4.0" {
        return validate_legacy(file);
    }
    v == "0.7.0"
        && file.metadata().is_ok_and(|m| m.len() == 6348288)
        && fs::read(file).is_ok_and(|b| {
            format!("{:X}", Sha256::digest(b))
                == "FA1571A6C061D2AA257CF9E8CA624B1480FF8EA690AEC555107BD21D1FFD5B5D"
        })
}
fn legacy() -> Option<(String, PathBuf)> {
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join("Previous").join("Timor.exe");
    let version = if bundled(&p, "0.7.0") {
        "0.7.0"
    } else if bundled(&p, "0.4.0") {
        "0.4.0"
    } else {
        return None;
    };
    Some((version.into(), p))
}
fn validate_legacy(file: &Path) -> bool {
    file.metadata().is_ok_and(|x| x.len() == 5628928)
        && fs::read(file).is_ok_and(|b| format!("{:X}", Sha256::digest(b)) == OLD)
}
pub(crate) fn newer(v: &str) -> bool {
    numbers(v) > numbers(VERSION)
}
fn stage(dir: &Path, file: &Path, v: &str) -> io::Result<(String, PathBuf)> {
    let data = fs::read(file)?;
    if !has_version(&data, v) {
        return Err(fail("Версия файла не совпадает с ожидаемой"));
    }
    let dest = named(dir, v);
    atomic(&dest, &data)?;
    atomic(&dest.with_file_name("sha256.txt"), sha256(&data).as_bytes())?;
    Ok((v.to_owned(), dest))
}
fn selected(dir: &Path, current: &str) -> Option<PathBuf> {
    let v = fs::read_to_string(dir.join("active.txt")).ok()?;
    numbers(&v)?;
    if v == current {
        return None;
    }
    let p = named(dir, &v);
    if !intact(&p, &v) {
        return None;
    }
    Some(p)
}
pub fn redirect(args: &[String]) -> bool {
    if args.len() > 1 {
        return false;
    }
    let dir = path();
    let Some(target) = selected(&dir, VERSION) else {
        return false;
    };
    // Spawn success alone is not a successful launch. Wait for the exact
    // checked child to reveal its own window, as for managed updates.
    let mut child = match Command::new(target).arg("--direct").spawn() {
        Ok(child) => child,
        Err(_) => {
            unsafe {
                startup_error(
                    "active-release-spawn-failed",
                    "Не удалось запустить выбранный выпуск. Откроется исходный Timor.",
                    None,
                );
            }
            return false;
        }
    };
    for _ in 0..120 {
        match child.try_wait() {
            Ok(Some(_)) => {
                unsafe {
                    startup_error(
                        "active-release-exited",
                        "Выбранный выпуск закрылся до появления окна. Откроется исходный Timor.",
                        None,
                    );
                }
                return false;
            }
            Ok(None) => {}
            Err(_) => break,
        }
        unsafe {
            let hw = FindWindowW(wide("Timor.Desktop.Rust").as_ptr(), wide("Timor").as_ptr());
            let mut pid = 0;
            if !hw.is_null() && IsWindowVisible(hw) != 0 {
                GetWindowThreadProcessId(hw, &mut pid);
                if pid == child.id() {
                    return true;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // A child whose status is unknown may still be starting. Do not kill it,
    // start a duplicate, change active.txt, or skip the file check.
    unsafe {
        startup_error("active-release-not-confirmed", "Не получено подтверждение появления окна выбранного выпуска. Другая копия не будет запущена. Если Timor не появится, закройте его и запустите исходный EXE с параметром --direct.", None);
    }
    true
}
pub fn finish(next: (String, PathBuf)) {
    let (ver, file) = next;
    let result = (|| -> io::Result<()> {
        let temporary = file
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|s| s == "Previous");
        if temporary {
            if !bundled(&file, &ver) {
                return Err(fail("Не удалось проверить предыдущую версию"));
            }
        } else if !intact(&file, &ver) {
            return Err(fail("Изменился файл обновления"));
        }
        let mut cmd = Command::new(&file);
        cmd.arg("--direct");
        let mut child = cmd.spawn()?;
        for _ in 0..120 {
            if child.try_wait()?.is_some() {
                return Err(fail("Новая версия закрылась до запуска"));
            }
            unsafe {
                let hw = FindWindowW(wide("Timor.Desktop.Rust").as_ptr(), wide("Timor").as_ptr());
                let mut pid = 0;
                if !hw.is_null() && IsWindowVisible(hw) != 0 {
                    GetWindowThreadProcessId(hw, &mut pid);
                    if pid == child.id() {
                        if !temporary {
                            atomic(&path().join("active.txt"), ver.as_bytes())?;
                        }
                        return Ok(());
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(fail(
            "Не получено подтверждение запуска. Версия по умолчанию не изменена.",
        ))
    })();
    if let Err(e) = result {
        unsafe {
            MessageBoxW(
                null_mut(),
                wide(&e.to_string()).as_ptr(),
                wide("Timor • Обновления").as_ptr(),
                MB_OK | MB_ICONWARNING,
            );
        }
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).arg("--direct").spawn();
        }
    }
}
#[derive(Default)]
pub struct Center {
    pub pending: Option<(String, PathBuf)>,
    pub previous: Option<(String, PathBuf)>,
    pub last: String,
    pub candidate: Option<(String, PathBuf)>,
    /// Newer GitHub release: version, download address and SHA-256.
    pub remote: Option<(String, String, String)>,
    job: Option<Receiver<online::Event>>,
}
impl Center {
    pub fn check_online(&mut self) {
        if self.job.is_none() {
            self.job = online::check();
        }
    }
    /// True when GitHub has a version newer than any file already on disk.
    pub fn offers_download(&self) -> bool {
        self.remote.as_ref().is_some_and(|(v, ..)| {
            self.candidate
                .as_ref()
                .is_none_or(|(local, _)| numbers(v) > numbers(local))
        })
    }
    pub fn poll(&mut self) -> Option<online::Event> {
        let event = match self.job.as_ref()?.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                return None;
            }
        };
        self.job = None;
        Some(event)
    }
    pub fn refresh(&mut self) {
        let dir = path();
        self.previous = latest(&dir, true)
            .and_then(|p| {
                Some((
                    fs::read_to_string(p.join("version.txt")).ok()?,
                    p.join("Timor.exe"),
                ))
            })
            .or_else(legacy);
        self.last = latest(&dir, false)
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "Копий пока нет".into());
    }
}
unsafe fn confirm(hw: HWND, msg: &str) -> bool {
    MessageBoxW(
        hw,
        wide(msg).as_ptr(),
        wide("Timor • Обновления").as_ptr(),
        MB_ICONQUESTION | MB_YESNO | MB_DEFBUTTON2 | MB_SETFOREGROUND,
    ) == IDYES
}
impl Desk {
    pub fn checkpoint(&self) -> io::Result<PathBuf> {
        self.write_config()?;
        backup(&path(), &std::env::current_exe()?)
    }
    pub unsafe fn maintenance(&mut self, hw: HWND, n: u8) -> io::Result<String> {
        let dir = path();
        match n {
            0 => {
                if online::REPOSITORY.is_none() {
                    return Ok(
                        "Сборка без привязки к GitHub. Используйте выпуск из своего репозитория."
                            .into(),
                    );
                }
                self.center.check_online();
                return Ok("Проверяется репозиторий…".into());
            }
            2 | 3 => {
                let (v, file) = match n {
                    2 => self
                        .center
                        .previous
                        .clone()
                        .ok_or_else(|| fail("Предыдущая версия не найдена"))?,
                    _ => self
                        .center
                        .candidate
                        .clone()
                        .ok_or_else(|| fail("Нет новой версии"))?,
                };
                if n != 2 && !newer(&v) {
                    return Err(fail("Эта версия уже установлена или старше текущей"));
                }
                let old = file
                    .parent()
                    .and_then(Path::file_name)
                    .is_some_and(|s| s == "Previous");
                let msg = if old {
                    format!("Открыть Timor {v} на один сеанс? Текущая версия останется основной. Перед запуском будут сохранены программа, настройки и заметка.")
                } else {
                    format!("Перейти на Timor {v}? Программа перезапустится с текущими настройками. Сначала будет создана резервная копия.")
                };
                if !confirm(hw, &msg) {
                    return Ok(String::new());
                }
                let target = if old {
                    if !bundled(&file, &v) {
                        return Err(fail("Файл предыдущей версии изменён"));
                    }
                    (v.clone(), file)
                } else {
                    stage(&dir, &file, &v)?
                };
                self.checkpoint()?;
                self.center.pending = Some(target);
                PostQuitMessage(0);
                Ok("Подготовка перезапуска…".into())
            }
            4 => {
                self.checkpoint()?;
                Ok("Копия программы, настроек и заметки создана".into())
            }
            5 => {
                let folder = dir.join("Backups");
                fs::create_dir_all(&folder)?;
                launch(&folder.to_string_lossy());
                Ok(String::new())
            }
            7 => {
                let Some(f) = choose(hw, "Настройки Timor\0desktop.json\0") else {
                    return Ok(String::new());
                };
                let p = PathBuf::from(f);
                let base = dir.join("Backups").canonicalize()?;
                let p = p.canonicalize()?;
                if !p.starts_with(base)
                    || p.file_name().and_then(|v| v.to_str()) != Some("desktop.json")
                {
                    return Err(fail("Выберите desktop.json в папке резервных копий Timor"));
                }
                let data = fs::read(&p)?;
                decode_config(&data).ok_or_else(|| fail("Не удалось прочитать профиль"))?;
                let note = p.with_file_name("note.txt");
                let note = if note.try_exists()? {
                    Some(fs::read(note)?)
                } else {
                    None
                };
                if !confirm(hw,"Восстановить профили и заметку из этой копии? Текущие данные сначала будут сохранены отдельно."){return Ok(String::new())}
                let checkpoint = self.checkpoint()?;
                restore(&dir, &checkpoint, &data, note.as_deref())?;
                self.c = load();
                self.wallpaper();
                self.icons();
                if let Some(p) = &self.player {
                    let _ = p.adjust(self.c.gains);
                }
                Ok("Профили и настройки восстановлены".into())
            }
            8 => {
                if self.center.job.is_some() {
                    return Ok("Подождите: идёт проверка или загрузка…".into());
                }
                let (v, url, hash) = self
                    .center
                    .remote
                    .clone()
                    .ok_or_else(|| fail("Нет новой версии"))?;
                self.center.job = Some(online::download(dir.join("Updates"), v, url, hash));
                Ok("Загрузка обновления…".into())
            }
            _ => Ok(String::new()),
        }
    }
    /// Called from the message loop; returns true when the page must be redrawn.
    pub unsafe fn online_update(&mut self, hw: HWND) -> bool {
        let Some(event) = self.center.poll() else {
            return false;
        };
        match event {
            online::Event::Checked(Ok(Some(found))) => {
                self.status = format!("В репозитории есть версия {}", found.0);
                self.center.remote = Some(found);
                if self.tab == 0 {
                    self.tab = 8;
                    self.center.refresh();
                }
            }
            online::Event::Checked(Ok(None)) => {
                self.center.remote = None;
                self.status = "Новых версий в репозитории нет".into();
            }
            online::Event::Checked(Err(e)) => self.status = e,
            online::Event::Downloaded(Ok(file)) => {
                // Same path as a local file: confirm, back up, restart.
                self.center.candidate = Some(file);
                self.status = self.maintenance(hw, 3).unwrap_or_else(|e| e.to_string());
            }
            online::Event::Downloaded(Err(e)) => self.status = e,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_order() {
        assert!(numbers("0.10.0") > numbers("0.5.0"));
        for bad in ["0..9", "0.1.2.3", "00.5.1", "../Timor", "1.2", "1.0.*"] {
            assert!(numbers(bad).is_none());
        }
        assert!(!newer(VERSION));
    }
    #[test]
    fn copies_restore_profiles_and_note() {
        let dir =
            std::env::temp_dir().join(format!("Timor-data-{}-{}", std::process::id(), date()));
        let mut c = Config::default();
        c.current = 3;
        c.profiles[3].cards[0][0] = 177;
        c.note = "Проверка".into();
        c.pins.push("Тест.exe".into());
        let a = serde_json::to_vec(&c).unwrap();
        atomic(&dir.join("desktop.json"), &a).unwrap();
        atomic(&dir.join("note.txt"), c.note.as_bytes()).unwrap();
        let exe = std::env::current_exe().unwrap();
        let before = backup(&dir, &exe).unwrap();
        assert_eq!(fs::read(before.join("desktop.json")).unwrap(), a);
        atomic(&dir.join("note.txt"), b"new").unwrap();
        let b = serde_json::to_vec(&Config::default()).unwrap();
        atomic(&dir.join("desktop.json"), &b).unwrap();
        let after = backup(&dir, &exe).unwrap();
        assert!(restore(&dir, &after, b"{", None).is_err());
        assert_eq!(fs::read(dir.join("desktop.json")).unwrap(), b);
        restore(
            &dir,
            &after,
            &fs::read(before.join("desktop.json")).unwrap(),
            Some(&fs::read(before.join("note.txt")).unwrap()),
        )
        .unwrap();
        assert_eq!(fs::read(dir.join("desktop.json")).unwrap(), a);
        assert_eq!(fs::read_to_string(dir.join("note.txt")).unwrap(), c.note);
        assert_eq!(fs::read(after.join("note.txt")).unwrap(), b"new");
        assert_eq!(fs::read(after.join("desktop.json")).unwrap(), b);
        assert_eq!(latest(&dir, false).unwrap(), after);
        assert!(
            dir.starts_with(std::env::temp_dir())
                && dir
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("Timor-data-")
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn stored_release() {
        let dir =
            std::env::temp_dir().join(format!("Timor-update-{}-{}", std::process::id(), date()));
        let mut exe = b"MZ".to_vec();
        exe.extend([0xbd, 0x04, 0xef, 0xfe, 0, 0, 1, 0]);
        exe.extend((99u32 << 16).to_le_bytes());
        exe.extend(0u32.to_le_bytes());
        let source = dir.join("download.exe");
        atomic(&source, &exe).unwrap();
        assert!(stage(&dir, &source, "98.0.0").is_err());
        let (_, installed) = stage(&dir, &source, "99.0.0").unwrap();
        atomic(&dir.join("active.txt"), b"99.0.0").unwrap();
        assert_eq!(selected(&dir, VERSION), Some(installed.clone()));
        exe.push(0);
        atomic(&installed, &exe).unwrap();
        assert!(selected(&dir, VERSION).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
}
