//! Versioned desktop preferences only. No shell fragments or paths from the file.
use crate::layout::{dir, Layout};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::Command;

type Values = BTreeMap<String, String>;
const LEGACY: &str = "Timor Desktop 1";
const MAGIC: &str = "Timor Desktop 2";
const EXTRA: &[&str] = &["local-apps", "lock-dock", "tile"];
const FIELDS: &[(&str, &str)] = &[
    ("theme", "light"),
    ("wall", "auto"),
    ("accent", "#176def"),
    ("effects", "normal"),
    ("opacity", "97"),
    ("panel-radio", "true"),
    ("panel-focus", "true"),
    ("panel-power", "true"),
    ("panel-media", "true"),
];
const DOCK: &[&str] = &["dock", "edge", "hide", "magnification", "pinned", "zoom"];

fn bad() -> io::Error {
    io::Error::other("Файл повреждён или имеет неподдерживаемый формат.")
}
fn valid(key: &str, v: &str) -> bool {
    match key {
        "local-apps" | "lock-dock" | "tile" => matches!(v, "true" | "false"),
        "theme" => matches!(v, "light" | "dark" | "auto"),
        "wall" => matches!(v, "auto" | "silk" | "day" | "night" | "prism"),
        "accent" => {
            v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|n| n.is_ascii_hexdigit())
        }
        "effects" => matches!(v, "normal" | "quiet" | "glass"),
        "opacity" => v.parse::<u8>().is_ok_and(|p| (60..=100).contains(&p)),
        "panel-radio" | "panel-focus" | "panel-power" | "panel-media" | "pinned" | "zoom" => {
            matches!(v, "true" | "false")
        }
        "dock" => matches!(v, "39" | "44" | "50" | "58" | "66"),
        "edge" => matches!(v, "left" | "right" | "bottom"),
        "hide" => matches!(v, "none" | "auto" | "intelligent"),
        "magnification" => matches!(v, "110" | "126" | "150" | "175"),
        "widgets" => {
            let raw = v.replace(';', "\n") + "\n";
            Layout::decode(&raw).encode() == raw
        }
        _ => false,
    }
}
fn encode(v: &Values) -> String {
    let version = if v.contains_key("tile") {
        MAGIC
    } else {
        LEGACY
    };
    let mut out = format!("{version}\n");
    for (k, v) in v {
        out.push_str(&format!("{k}={v}\n"))
    }
    out
}
fn decode(raw: &str) -> io::Result<Values> {
    let mut lines = raw.lines();
    let legacy = match lines.next() {
        Some(LEGACY) => true,
        Some(MAGIC) => false,
        _ => return Err(bad()),
    };
    let mut data = Values::new();
    for line in lines {
        let (key, value) = line.split_once('=').ok_or_else(bad)?;
        if !valid(key, value) || data.insert(key.into(), value.into()).is_some() {
            return Err(bad());
        }
    }
    if !data.contains_key("widgets")
        || FIELDS.iter().any(|(k, _)| !data.contains_key(*k))
        || DOCK.iter().any(|k| !data.contains_key(*k))
        || EXTRA.iter().any(|k| data.contains_key(*k) == legacy)
    {
        return Err(bad());
    }
    Ok(data)
}
fn read(path: &Path) -> io::Result<Values> {
    let info = path.symlink_metadata()?;
    if !info.is_file() || info.len() > 4096 {
        return Err(bad());
    }
    let mut text = String::new();
    File::open(path)?.take(4097).read_to_string(&mut text)?;
    if text.len() > 4096 {
        return Err(bad());
    }
    decode(&text)
}
fn current() -> io::Result<Values> {
    let mut data = Values::new();
    for &(key, fallback) in FIELDS {
        let v = match fs::read_to_string(dir().join(key)) {
            Ok(raw) if key == "wall" && raw.starts_with('/') => "auto".into(),
            Ok(raw) => raw.trim().to_owned(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => fallback.into(),
            Err(e) => return Err(e),
        };
        data.insert(key.into(), v);
    }
    for &key in DOCK.iter().chain(EXTRA) {
        let out = Command::new("timor-setting").args(["get", key]).output()?;
        if !out.status.success() {
            return Err(io::Error::other("Не удалось прочитать параметры Dock."));
        }
        let value = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        data.insert(key.into(), value);
    }
    if let Ok(saved) = fs::read_to_string(dir().join("zoom-before-quiet")) {
        data.insert("zoom".into(), saved.trim().into());
    }
    let raw = Layout::load().encode();
    data.insert("widgets".into(), raw.trim_end().replace('\n', ";"));
    decode(&encode(&data))
}
fn create(path: &Path, content: &str) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    if let Err(e) = file
        .write_all(content.as_bytes())
        .and_then(|_| file.sync_all())
    {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}
fn replace(key: &str, content: &str) -> io::Result<()> {
    let tmp = dir().join(format!(".{key}-{}.tmp", std::process::id()));
    create(&tmp, content)?;
    if let Err(e) = fs::rename(&tmp, dir().join(key)) {
        let _ = fs::remove_file(tmp);
        return Err(e);
    }
    Ok(())
}
fn call(tool: &str, args: &[&str]) -> io::Result<()> {
    if Command::new(tool).args(args).status()?.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Не удалось применить настройки ({tool})."
        )))
    }
}
fn apply(data: &Values) -> io::Result<()> {
    let custom = fs::read_to_string(dir().join("wall")).is_ok_and(|v| v.starts_with('/'));
    for &(key, _) in FIELDS {
        if key != "effects" && !(key == "wall" && custom) {
            replace(key, &data[key])?;
        }
    }
    let theme = if data["theme"] == "auto" {
        "resume"
    } else {
        &data["theme"]
    };
    call("timor-look", &[theme])?;
    if !custom && data["wall"] != "auto" {
        call("timor-look", &[&data["wall"]])?
    }
    for &key in DOCK.iter().chain(EXTRA) {
        if let Some(value) = data.get(key) {
            call("timor-setting", &["set", key, value])?
        }
    }
    call("timor-effects", &[&data["effects"]])?;
    if fs::read_to_string(dir().join("effects"))?.trim() != data["effects"] {
        return Err(io::Error::other("Выбранный режим эффектов недоступен."));
    }
    replace("widgets", &(data["widgets"].replace(';', "\n") + "\n"))?;
    call("systemctl", &["--user", "restart", "timor-widgets.service"])
}
fn restore(
    target: &Values,
    old: &Values,
    mut write: impl FnMut(&Values) -> io::Result<()>,
) -> io::Result<()> {
    if let Err(err) = write(target) {
        if write(old).is_err() {
            return Err(io::Error::other(format!(
                "{err} Откат не завершён. Используйте «Вернуть» после устранения ошибки."
            )));
        }
        return Err(io::Error::other(format!(
            "{err} Предыдущие настройки возвращены."
        )));
    }
    Ok(())
}
pub fn run(mode: &str, arg: Option<OsString>) -> io::Result<()> {
    fs::create_dir_all(dir())?;
    let undo = "previous.timor";
    let path = if mode == "--undo-desktop" {
        dir().join(undo)
    } else {
        arg.ok_or_else(bad)?.into()
    };
    if mode == "--save-desktop" {
        return create(&path, &encode(&current()?));
    }
    let next = read(&path)?;
    let old = current()?;
    if mode != "--undo-desktop" {
        replace(undo, &encode(&old))?
    }
    restore(&next, &old, apply)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Values {
        let mut data: Values = FIELDS
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        for (&key, v) in DOCK
            .iter()
            .zip(["44", "bottom", "intelligent", "126", "false", "true"])
        {
            data.insert(key.into(), v.into());
        }
        data.insert("widgets".into(), "1 0 1;0 10 20;2 10000 0".into());
        data
    }
    #[test]
    fn portable_layout() {
        let data = sample();
        assert_eq!(decode(&encode(&data)).unwrap(), data);
        assert!(valid("widgets", "1 0 0"));
        assert!(!valid("widgets", "1 0 1;0 10001 0"));
        assert!(!valid("widgets", "1 0 1;0 1 1;0 2 2"));
    }
    #[test]
    fn v2_requires_all_switches_and_legacy_omits_them() {
        let mut d = sample();
        assert!(encode(&d).starts_with(LEGACY));
        for key in EXTRA {
            d.insert((*key).into(), "false".into());
        }
        let text = encode(&d);
        assert!(text.starts_with(MAGIC));
        assert_eq!(decode(&text).unwrap(), d);
        for bad in [
            text.replace(MAGIC, LEGACY),
            text.replace("tile=false", "tile=0"),
            text.replace("lock-dock=false\n", ""),
            text.replace("dock=44\n", ""),
        ] {
            assert!(decode(&bad).is_err());
        }
    }
    #[test]
    fn reject_invalid_preferences() {
        let mut bad_opacity = sample();
        bad_opacity.insert("opacity".into(), "1000".into());
        let s = encode(&sample());
        for v in [
            s.replace("wall=auto", "wall=/tmp/file"),
            s.replace("dock=44", "dock=1"),
            encode(&bad_opacity),
            s.clone() + "theme=dark\n",
            s.clone() + "other=hello\n",
            s.replace("theme=light\n", ""),
        ] {
            assert_ne!(s, v, "test must modify the profile");
            assert!(decode(&v).is_err())
        }
    }
    #[test]
    fn undo_on_error() {
        let old = sample();
        let mut new = old.clone();
        new.insert("theme".into(), "dark".into());
        let mut writes = vec![];
        let result = restore(&new, &old, |v| {
            writes.push(v["theme"].clone());
            if v == &new {
                Err(bad())
            } else {
                Ok(())
            }
        });
        assert!(result.is_err());
        assert_eq!(writes, ["dark", "light"]);
    }
    #[test]
    fn never_replace_export() {
        let path = std::env::temp_dir().join(format!("timor-{}-backup.timor", std::process::id()));
        create(&path, &encode(&sample())).unwrap();
        assert!(create(&path, "").is_err());
        assert_eq!(read(&path).unwrap(), sample());
        fs::remove_file(path).unwrap()
    }
}
