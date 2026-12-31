//! Search is built only when invoked. No persistent index, shell evaluation or network lookup.
use super::PAGES;
use std::{
    env, fs,
    io::{BufRead, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
enum Target {
    Setting(usize, usize),
    App(PathBuf),
    File(PathBuf),
}
type Row = (String, String, Target);
fn safe(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(|c| c.is_control())
}
// Index the other keyboard layout once per label, without changing the displayed name.
pub(super) fn alternate(name: &str) -> String {
    const US: &str = "qwertyuiop[]asdfghjkl;'zxcvbnm,.\x60";
    const RU: &str = "йцукенгшщзхъфывапролджэячсмитьбюё";
    name.to_lowercase()
        .chars()
        .map(|c| {
            if let Some(i) = US.find(c) {
                RU.chars().nth(i).unwrap_or(c)
            } else if let Some(i) = RU.chars().position(|k| k == c) {
                US.as_bytes()[i] as char
            } else {
                c
            }
        })
        .collect()
}
fn row_text(name: &str, icon: &str) -> String {
    format!("{name}\0icon\x1f{icon}\x1fmeta\x1f{}", alternate(name))
}
fn app(f: impl Read) -> Option<(String, String)> {
    let (mut is_app, mut launchable, mut regional) = (false, false, String::new());
    let (mut name, mut ru, mut icon) = (String::new(), String::new(), String::new());
    let mut in_entry = false;
    for line in BufReader::new(f.take(256 * 1024)).lines().take(400) {
        let line = line.ok()?;
        if line.starts_with('[') {
            if in_entry {
                break;
            }
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k {
            "Name" => name = v.into(),
            "Name[ru]" => ru = v.into(),
            "Name[ru_RU]" => regional = v.into(),
            "Exec" if !v.is_empty() => launchable = true,
            "DBusActivatable" if v == "true" => launchable = true,
            "Icon" => icon = v.into(),
            "Hidden" | "NoDisplay" if v == "true" => return None,
            "OnlyShowIn" if !v.split(';').any(|de| de == "XFCE") => return None,
            "NotShowIn" if v.split(';').any(|de| de == "XFCE") => return None,
            "Type" => is_app = v == "Application",
            _ => {}
        }
    }
    if !is_app || !launchable {
        return None;
    }
    if !regional.is_empty() {
        name = regional;
    } else if !ru.is_empty() {
        name = ru;
    }
    if !safe(&name) {
        return None;
    }
    if !safe(&icon) {
        icon = "application-x-executable".into();
    }
    Some((name, icon))
}
fn applications(home: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(local) = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        dirs.push(local);
    } else if home.is_absolute() {
        dirs.push(home.join(".local/share"));
    }
    if home.is_absolute() {
        dirs.push(home.join(".local/share/flatpak/exports/share"));
    }
    if let Some(paths) = env::var_os("XDG_DATA_DIRS").filter(|s| !s.is_empty()) {
        dirs.extend(env::split_paths(&paths).filter(|p| p.is_absolute()));
    } else {
        dirs.extend([
            PathBuf::from("/usr/local/share"),
            PathBuf::from("/usr/share"),
        ]);
    }
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share"));
    let mut seen = std::collections::BTreeSet::new();
    dirs.into_iter()
        .filter(|d| seen.insert(d.clone()))
        .map(|d| d.join("applications"))
        .collect()
}
fn rows(home: &Path) -> Vec<Row> {
    let mut rows = Vec::new();
    for (i, p) in PAGES.iter().enumerate() {
        for (j, t) in p.2.iter().enumerate() {
            if t.3[0] != "timor-search" {
                rows.push((
                    format!("{}   ·   {}", t.0, t.1),
                    t.2.to_string(),
                    Target::Setting(i, j),
                ));
            }
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for dir in applications(home) {
        let Ok(contents) = fs::read_dir(dir) else {
            continue;
        };
        for f in contents.flatten() {
            let p = f.path();
            if p.extension().is_some_and(|s| s == "desktop") && seen.insert(f.file_name()) {
                // An override marked Hidden must still mask the lower priority desktop ID.
                if !p.is_file() || f.file_name() == "timor-search.desktop" {
                    continue;
                }
                if let Some((name, icon)) = fs::File::open(&p).ok().and_then(app) {
                    rows.push((name, icon, Target::App(p)));
                }
            }
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows
}
fn file_icon(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "svg" => "image-x-generic",
        "mp4" | "mkv" | "webm" | "mov" | "avi" => "video-x-generic",
        "mp3" | "flac" | "wav" | "ogg" | "m4a" => "audio-x-generic",
        "pdf" => "application-pdf",
        "zip" | "7z" | "gz" | "tar" | "rar" => "package-x-generic",
        _ => "text-x-generic",
    }
}
// Send app results first, then scan the home directory only while rofi is reading.
fn files(home: &Path, mut emit: impl FnMut(Row) -> bool) {
    if !home.is_absolute() || home.parent().is_none() {
        return;
    }
    let mut queue = std::collections::VecDeque::from([(home.to_path_buf(), 0)]);
    let mut budget = 3500;
    while let Some((dir, d)) = queue.pop_front() {
        if budget == 0 {
            break;
        }
        let Ok(contents) = fs::read_dir(dir) else {
            continue;
        };
        for f in contents.flatten() {
            if budget == 0 {
                break;
            }
            budget -= 1;
            let Some(name) = f.file_name().to_str().map(String::from) else {
                continue;
            };
            if !safe(&name)
                || name.starts_with('.')
                || matches!(name.as_str(), "target" | "node_modules" | "venv")
            {
                continue;
            }
            let Ok(kind) = f.file_type() else { continue };
            if !kind.is_file() && !kind.is_dir() {
                continue;
            }
            if kind.is_dir() && d < 3 {
                queue.push_back((f.path(), d + 1));
            }
            let icon = if kind.is_dir() {
                "folder"
            } else {
                file_icon(&f.path())
            };
            let text = f
                .path()
                .strip_prefix(home)
                .unwrap()
                .to_string_lossy()
                .to_string();
            if !emit((text, icon.to_string(), Target::File(f.path()))) {
                return;
            }
        }
    }
}
fn tell(title: &str, text: &str) {
    let _ = Command::new("notify-send")
        .args(["-a", "Timor", "--", title, text])
        .status();
}
pub fn index() {
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let mut data = rows(&home);
    let mut cmd = Command::new("rofi");
    let Ok(mut child) = cmd
        .args([
            "-dmenu",
            "-i",
            "-show-icons",
            "-format",
            "i:f",
            "-kb-custom-1",
            "Alt+Return",
            "-matching",
            "fuzzy",
            "-p",
            "Поиск",
            "-theme",
            "/usr/share/timor/search.rasi",
            "-mesg",
            "Enter   открыть      Alt + Enter   папка      Ctrl + Enter   вычислить",
            "-kb-accept-custom",
            "Control+Return",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    else {
        return;
    };
    if let Some(pipe) = child.stdin.take() {
        let mut out = BufWriter::new(pipe);
        let sent = data
            .iter()
            .try_for_each(|(name, icon, _)| writeln!(out, "{}", row_text(name, icon)));
        if sent.is_ok() && out.flush().is_ok() {
            files(&home, |row| {
                if writeln!(out, "{}", row_text(&row.0, &row.1)).is_err() {
                    return false;
                }
                data.push(row);
                true
            });
        }
    }
    let Ok(output) = child.wait_with_output() else {
        return;
    };
    let reveal = output.status.code() == Some(10);
    if !output.status.success() && !reveal {
        return;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let Some((raw, query)) = text.trim().split_once(':') else {
        return;
    };
    let Some((_, _, target)) = raw.parse::<usize>().ok().and_then(|i| data.get(i)) else {
        if !reveal {
            if expression(query).is_some() {
                calculate(query);
            } else {
                tell(
                    "Поиск",
                    "Совпадений нет. Проверьте запрос или откройте расширенный поиск через Win + F.",
                );
            }
        }
        return;
    };
    if reveal {
        if let Target::File(path) = target {
            if let Some(parent) = path.parent() {
                let _ = Command::new("timor-files").arg(parent).spawn();
            }
        } else {
            tell(
                "Поиск",
                "Выберите файл или папку, чтобы перейти к расположению.",
            );
        }
        return;
    }
    let mut exec = match target {
        Target::Setting(i, j) => {
            let args = PAGES[*i].2[*j].3;
            let mut c = Command::new(args[0]);
            c.args(&args[1..]);
            c
        }
        Target::App(path) => {
            let mut c = Command::new("gio");
            c.arg("launch").arg(path);
            c
        }
        Target::File(path) => {
            if path.is_file() {
                super::files::open(path, false);
                return;
            }
            if !path.is_dir() {
                tell("Поиск", "Файл перемещён или удалён.");
                return;
            }
            let mut c = Command::new("timor-files");
            c.arg(path);
            c
        }
    };
    if exec.spawn().is_err() {
        tell("Timor", "Не удалось открыть выбранный объект");
    }
}
fn expression(s: &str) -> Option<String> {
    let s = s
        .trim()
        .trim_start_matches('=')
        .replace(',', ".")
        .replace('×', "*")
        .replace('÷', "/")
        .replace('−', "-")
        .to_lowercase();
    if s.len() > 96 || !s.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut normalized = String::new();
    let mut token = String::new();
    for c in s.chars().chain([' ']) {
        if c.is_alphabetic() {
            token.push(c);
            continue;
        }
        if !token.is_empty() {
            normalized.push_str(match token.as_str() {
                "км" | "km" => " km ",
                "м" | "m" => " m ",
                "см" | "cm" => " cm ",
                "мм" | "mm" => " mm ",
                "кг" | "kg" => " kg ",
                "г" | "g" => " g ",
                "ч" | "h" => " h ",
                "мин" | "min" => " min ",
                "с" | "s" => " s ",
                "in" | "дюйм" | "дюймов" => " inch ",
                "миль" | "mi" => " mi ",
                "в" | "to" => " to ",
                _ => return None,
            });
            token.clear();
        }
        if !c.is_ascii_digit() && !" +-*/().%".contains(c) {
            return None;
        }
        normalized.push(c);
    }
    if normalized.trim_start().starts_with('-') {
        normalized.insert(0, '0')
    }
    Some(normalized.trim().to_owned())
}
fn calculate(raw: &str) {
    if let Some(expr) = expression(raw) {
        if let Ok(o) = Command::new("timeout")
            .args(["2", "qalc", "-t", expr.trim()])
            .output()
        {
            if o.status.success() && !o.stdout.is_empty() {
                let result = String::from_utf8_lossy(&o.stdout);
                tell("Результат", result.trim());
                return;
            }
        }
    }
    tell("Вычисления", "Например, 125 × 4 или 15 км в м");
}
pub fn compute() {
    if let Some(s) = env::args().nth(2) {
        calculate(&s);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_search() {
        assert_eq!(alternate("Настройки"), "yfcnhjqrb");
        assert_eq!(alternate("Firefox"), "ашкуащч");
        assert_eq!(alternate(&alternate("ёжик")), "ёжик");
        assert_eq!(
            row_text("Файлы", "folder"),
            "Файлы\0icon\x1ffolder\x1fmeta\x1fafqks"
        );
        assert_eq!(file_icon(Path::new("Клип.MP4")), "video-x-generic");
    }
    #[test]
    fn desktop_entries() {
        let base="[Desktop Entry]\nType=Application\nName=Files\nName[ru_RU]=Файлы\nName[ru]=Папки\nExec=files\n";
        let parse = |extra: &str| app(format!("{base}{extra}").as_bytes());
        assert_eq!(
            parse("OnlyShowIn=GNOME;XFCE;\n[Desktop Action Action]\nName=Other")
                .unwrap()
                .0,
            "Файлы"
        );
        for bad in [
            "OnlyShowIn=XFCE2;",
            "NotShowIn=XFCE;",
            "Hidden=true",
            "NoDisplay=true",
            "Name[ru_RU]=Bad\x1f",
        ] {
            assert!(parse(bad).is_none());
        }
        assert!(app(b"[Desktop Entry]\nName=Bad\n".as_slice()).is_none());
    }
    #[test]
    fn expressions() {
        assert_eq!(expression("=7×4÷2−1"), Some("7*4/2-1".into()));
        assert!(expression("1,5 км в м").unwrap().contains(" to "));
        assert!(expression("12 * (4-1)").is_some());
        for s in ["1;exit", "read(1)", "$(1)", "--file", "km", "1\n2"] {
            assert!(expression(s).is_none());
        }
    }
}
