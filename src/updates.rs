use super::*;
use sha2::{Digest, Sha256};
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
fn numbers(s: &str) -> Option<[u32; 3]> {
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
type Ptr = *mut std::ffi::c_void;
#[link(name = "bcrypt")]
extern "system" {
    fn BCryptOpenAlgorithmProvider(
        h: *mut Ptr,
        id: *const u16,
        implementation: *const u16,
        flags: u32,
    ) -> i32;
    fn BCryptImportKeyPair(
        h: Ptr,
        k: Ptr,
        kind: *const u16,
        key: *mut Ptr,
        data: *const u8,
        len: u32,
        flags: u32,
    ) -> i32;
    fn BCryptVerifySignature(
        key: Ptr,
        pad: *const *const u16,
        hash: *const u8,
        hlen: u32,
        sig: *const u8,
        slen: u32,
        flags: u32,
    ) -> i32;
    fn BCryptDestroyKey(key: Ptr) -> i32;
    fn BCryptCloseAlgorithmProvider(h: Ptr, flags: u32) -> i32;
}
fn verified(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 4096 || !bytes.starts_with(b"MZ") {
        return None;
    }
    let (body, sig) = bytes.split_at(bytes.len() - 256);
    let tag = &body[body.len() - 24..];
    if &tag[..8] != b"TIMORV01" {
        return None;
    }
    let v = std::str::from_utf8(&tag[8..]).ok()?.trim_end_matches(' ');
    numbers(v)?;
    let digest = Sha256::digest(body);
    let public = include_bytes!("../assets/release-key.bin");
    unsafe {
        let mut alg = null_mut();
        let mut key = null_mut();
        if BCryptOpenAlgorithmProvider(&mut alg, wide("RSA").as_ptr(), null(), 0) < 0 {
            return None;
        }
        let mut valid = false;
        if BCryptImportKeyPair(
            alg,
            null_mut(),
            wide("RSAPUBLICBLOB").as_ptr(),
            &mut key,
            public.as_ptr(),
            public.len() as u32,
            0,
        ) >= 0
        {
            let sha = wide("SHA256");
            valid = BCryptVerifySignature(
                key,
                &sha.as_ptr(),
                digest.as_ptr(),
                32,
                sig.as_ptr(),
                256,
                2,
            ) >= 0;
            BCryptDestroyKey(key);
        }
        BCryptCloseAlgorithmProvider(alg, 0);
        valid.then(|| v.to_owned())
    }
}
fn read_release(file: &Path) -> io::Result<(String, Vec<u8>)> {
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > 128 * 1024 * 1024 {
        return Err(fail("Неверный размер файла обновления"));
    }
    let data = fs::read(file)?;
    let version =
        verified(&data).ok_or_else(|| fail("Подпись Timor не подтверждена. Файл отклонён."))?;
    Ok((version, data))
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
fn legacy() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join("Previous").join("Timor.exe");
    p.is_file().then_some(p)
}
fn validate_legacy(file: &Path) -> bool {
    file.metadata().is_ok_and(|x| x.len() == 5628928)
        && fs::read(file).is_ok_and(|b| format!("{:X}", Sha256::digest(b)) == OLD)
}
fn newer(v: &str) -> bool {
    numbers(v) > numbers(VERSION)
}
fn stage(dir: &Path, file: &Path) -> io::Result<(String, PathBuf)> {
    let (v, data) = read_release(file)?;
    let dest = named(dir, &v);
    if !dest.is_file() || fs::read(&dest)? != data {
        atomic(&dest, &data)?;
    }
    if read_release(&dest)?.0 != v {
        return Err(fail("Ошибка проверки сохранённой копии"));
    }
    Ok((v, dest))
}
fn selected(dir: &Path, current: &str) -> Option<PathBuf> {
    let v = fs::read_to_string(dir.join("active.txt")).ok()?;
    numbers(&v)?;
    if v == current {
        return None;
    }
    let p = named(dir, &v);
    if read_release(&p).ok()?.0 != v {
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
    // verified child to reveal its own window, as for managed updates.
    let mut child = match Command::new(target).arg("--direct").spawn() {
        Ok(child) => child,
        Err(_) => {
            unsafe { startup_error("active-release-spawn-failed", "Не удалось запустить выбранный подписанный выпуск. Откроется исходный Timor.", None); }
            return false;
        }
    };
    for _ in 0..120 {
        match child.try_wait() {
            Ok(Some(_)) => {
                unsafe { startup_error("active-release-exited", "Выбранный выпуск закрылся до появления окна. Откроется исходный Timor.", None); }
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
    // start a duplicate, change active.txt, or bypass signature validation.
    unsafe { startup_error("active-release-not-confirmed", "Не получено подтверждение появления окна выбранного выпуска. Другая копия не будет запущена. Если Timor не появится, закройте его и запустите исходный EXE с параметром --direct.", None); }
    true
}
pub fn finish(next: (String, PathBuf)) {
    let (ver, file) = next;
    let result = (|| -> io::Result<()> {
        if ver == "0.4.0" {
            if !validate_legacy(&file) {
                return Err(fail("Не удалось проверить версию 0.4"));
            }
        } else if read_release(&file)?.0 != ver {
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
                        if ver != "0.4.0" {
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
}
impl Center {
    pub fn refresh(&mut self) {
        let dir = path();
        self.previous = latest(&dir, true)
            .and_then(|p| {
                Some((
                    fs::read_to_string(p.join("version.txt")).ok()?,
                    p.join("Timor.exe"),
                ))
            })
            .or_else(|| legacy().map(|f| ("0.4.0".into(), f)));
        self.last = latest(&dir, false)
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "Копий пока нет".into());
    }
    pub fn check(&mut self) {
        self.candidate = None;
        if let Ok(list) = fs::read_dir(path().join("Updates")) {
            for f in list.flatten().take(64) {
                let p = f.path();
                if !p
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                {
                    continue;
                }
                if let Ok((v, _)) = read_release(&p) {
                    if newer(&v)
                        && self
                            .candidate
                            .as_ref()
                            .is_none_or(|(last, _)| numbers(&v) > numbers(last))
                    {
                        self.candidate = Some((v, p));
                    }
                }
            }
        }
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
                self.center.check();
                return Ok(if self.center.candidate.is_some() {
                    "Доступно обновление"
                } else {
                    "В папке Updates нет более новой подписанной версии"
                }
                .into());
            }
            1 | 2 | 3 => {
                let (v, file) = match n {
                    1 => {
                        let Some(file) = choose(hw, "Обновление Timor\0*.exe\0") else {
                            return Ok(String::new());
                        };
                        let file = PathBuf::from(file);
                        (read_release(&file)?.0, file)
                    }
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
                let old = v == "0.4.0";
                let msg = if old {
                    "Открыть Timor 0.4.0 на один сеанс? Текущая версия останется основной. Перед запуском будут сохранены программа, настройки и заметка.".to_string()
                } else {
                    format!("Перейти на Timor {v}? Программа перезапустится с текущими настройками. Сначала будет создана резервная копия.")
                };
                if !confirm(hw, &msg) {
                    return Ok(String::new());
                }
                let target = if old && validate_legacy(&file) {
                    (v.clone(), file)
                } else {
                    stage(&dir, &file)?
                };
                if target.0 != v {
                    return Err(fail("Изменился файл обновления"));
                }
                self.checkpoint()?;
                self.center.pending = Some(target);
                PostQuitMessage(0);
                Ok("Подготовка перезапуска…".into())
            }
            4 => {
                self.checkpoint()?;
                Ok("Копия программы, настроек и заметки создана".into())
            }
            5 | 6 => {
                let folder = dir.join(if n == 5 { "Backups" } else { "Updates" });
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
                let _: Config = serde_json::from_slice(&data)?;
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
            _ => Ok(String::new()),
        }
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
    fn signed_store() {
        let Some(f) = std::env::var_os("TIMOR_RELEASE") else {
            return;
        };
        let signed = PathBuf::from(f);
        let (ver, mut bytes) = read_release(&signed).unwrap();
        assert_eq!(ver, VERSION);
        let dir =
            std::env::temp_dir().join(format!("Timor-update-{}-{}", std::process::id(), date()));
        let (_, installed) = stage(&dir, &signed).unwrap();
        atomic(&dir.join("active.txt"), VERSION.as_bytes()).unwrap();
        assert_eq!(selected(&dir, "0.4.0"), Some(installed.clone()));
        assert!(selected(&dir, VERSION).is_none());
        bytes[2200] ^= 1;
        assert!(verified(&bytes).is_none());
        atomic(&installed, &bytes).unwrap();
        assert!(selected(&dir, "0.4.0").is_none());
        stage(&dir, &signed).unwrap();
        assert!(selected(&dir, "0.4.0").is_some());
        if let Some(old) = std::env::var_os("TIMOR_PREVIOUS") {
            assert!(validate_legacy(Path::new(&old)));
        }
        assert!(
            dir.starts_with(std::env::temp_dir())
                && dir
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("Timor-update-")
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
