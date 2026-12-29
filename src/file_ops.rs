//! Single-item operations in the current folder. Never replace an existing target.
use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
};
pub fn child(parent: &Path, name: &str) -> io::Result<PathBuf> {
    if name.trim().is_empty()
        || name
            .chars()
            .any(|c| c.is_control() || c == '/' || c == '\\')
        || !matches!(
            Path::new(name).components().collect::<Vec<_>>().as_slice(),
            [Component::Normal(_)]
        )
    {
        return Err(io::Error::new(ErrorKind::InvalidInput, "Недопустимое имя"));
    }
    Ok(parent.join(name))
}
pub fn suggest(dir: &Path, source: &Path) -> Option<String> {
    let name = source.file_name()?.to_str()?;
    if fs::symlink_metadata(dir.join(name)).is_err_and(|e| e.kind() == ErrorKind::NotFound) {
        return Some(name.into());
    }
    let stem = source.file_stem()?.to_str()?;
    let ext = source
        .extension()
        .and_then(|v| v.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    for n in 1..=999 {
        let suffix = if n == 1 {
            "".to_owned()
        } else {
            format!(" {n}")
        };
        let t = format!("{stem} — копия{suffix}{ext}");
        if fs::symlink_metadata(dir.join(&t)).is_err_and(|e| e.kind() == ErrorKind::NotFound) {
            return Some(t);
        }
    }
    None
}
#[cfg(target_os = "linux")]
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    use std::{
        ffi::{c_char, CString},
        os::unix::ffi::OsStrExt,
    };
    extern "C" {
        fn renameat2(
            oldfd: i32,
            old: *const c_char,
            newfd: i32,
            new: *const c_char,
            flags: u32,
        ) -> i32;
    }
    let a = CString::new(from.as_os_str().as_bytes())?;
    let b = CString::new(to.as_os_str().as_bytes())?;
    // AT_FDCWD, RENAME_NOREPLACE. Do not retry with a replacing rename.
    if unsafe { renameat2(-100, a.as_ptr(), -100, b.as_ptr(), 1) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
#[cfg(not(target_os = "linux"))]
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    // Test host. hard_link also fails if the destination is occupied.
    fs::hard_link(from, to)?;
    fs::remove_file(from)
}
pub fn copy(from: &Path, to: &Path, cancel: &AtomicBool, done: &AtomicU64) -> io::Result<()> {
    let meta = fs::symlink_metadata(from)?;
    if !meta.file_type().is_file() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut reader = fs::File::open(from)?;
    let folder = to.parent().ok_or(ErrorKind::InvalidInput)?;
    let tmp = folder.join(format!(
        ".timor-{}-{}.part",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut out = opts.open(&tmp)?;
    let result = (|| {
        let mut buf = vec![0; 256 * 1024];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(ErrorKind::Interrupted.into());
            }
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            done.fetch_add(n as u64, Ordering::Relaxed);
        }
        out.sync_all()?;
        drop(out);
        if cancel.load(Ordering::Relaxed) {
            return Err(ErrorKind::Interrupted.into());
        }
        rename(&tmp, to)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
pub fn explain(e: &io::Error) -> &'static str {
    match e.kind() {
        ErrorKind::AlreadyExists => "Это имя занято. Укажите другое имя.",
        ErrorKind::InvalidInput => "Введите имя без разделителей пути и служебных символов.",
        ErrorKind::PermissionDenied => "Не хватает прав на изменение этой папки.",
        ErrorKind::NotFound => "Файл или папка больше не доступны.",
        ErrorKind::Interrupted => "Копирование отменено.",
        _ if e.raw_os_error() == Some(28) => "На носителе закончилось место.",
        _ => "Операция не выполнена. Проверьте доступ и свободное место.",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_names() {
        let p = Path::new("folder");
        for v in [
            ".", "..", "", "   ", "../x", "a/b", "a\\b", "x\n", "/", "/x", "x/", "a\0b",
        ] {
            assert!(child(p, v).is_err(), "{v:?}")
        }
        assert_eq!(child(p, "Фото 2026").unwrap(), p.join("Фото 2026"));
    }
    #[test]
    fn conflicts_and_cancel() {
        let dir = std::env::temp_dir().join(format!(
            "timor-files-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let a = dir.join("Планы.txt");
        let b = dir.join("existing");
        fs::write(&a, "текст").unwrap();
        fs::write(&b, "сохранить").unwrap();
        let stop = AtomicBool::new(false);
        let progress = AtomicU64::new(0);
        assert_eq!(rename(&a, &b).unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(
            copy(&a, &b, &stop, &progress).unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(&b).unwrap(), "сохранить");
        let c = dir.join(suggest(&dir, &a).unwrap());
        assert_eq!(c, dir.join("Планы — копия.txt"));
        stop.store(true, Ordering::Relaxed);
        assert_eq!(
            copy(&a, &c, &stop, &progress).unwrap_err().kind(),
            ErrorKind::Interrupted
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        stop.store(false, Ordering::Relaxed);
        copy(&a, &c, &stop, &progress).unwrap();
        assert_eq!(fs::read_to_string(&c).unwrap(), "текст");
        let d = dir.join("Финал.txt");
        rename(&c, &d).unwrap();
        for f in [a, b, d] {
            fs::remove_file(f).unwrap()
        }
        fs::remove_dir(dir).unwrap();
    }
}
