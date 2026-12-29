//! Search is built only when invoked. No persistent index, shell evaluation or network lookup.
use super::PAGES;
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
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
fn app(path: &Path) -> Option<(String, String)> {
    let f = fs::File::open(path).ok()?;
    let (mut name, mut ru, mut icon) = (String::new(), String::new(), String::new());
    let mut in_entry = false;
    for line in BufReader::new(f).lines().take(400) {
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
            "Icon" => icon = v.into(),
            "Hidden" | "NoDisplay" if v == "true" => return None,
            "OnlyShowIn" if !v.contains("XFCE") => return None,
            "NotShowIn" if v.contains("XFCE") => return None,
            "Type" if v != "Application" => return None,
            _ => {}
        }
    }
    if !ru.is_empty() {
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
fn rows() -> Vec<Row> {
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
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let mut seen = std::collections::BTreeSet::new();
    for dir in [
        home.join(".local/share/flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        PathBuf::from("/usr/share/applications"),
    ] {
        let Ok(contents) = fs::read_dir(dir) else {
            continue;
        };
        for f in contents.flatten() {
            let p = f.path();
            if p.extension().is_some_and(|s| s == "desktop") && seen.insert(f.file_name()) {
                if let Some((name, icon)) = app(&p) {
                    rows.push((name, icon, Target::App(p)));
                }
            }
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    if !home.is_absolute() {
        return rows;
    }
    let mut queue = std::collections::VecDeque::from([(home.clone(), 0)]);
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
                "text-x-generic"
            };
            let text = f
                .path()
                .strip_prefix(&home)
                .unwrap()
                .to_string_lossy()
                .to_string();
            rows.push((text, icon.to_string(), Target::File(f.path())));
        }
    }
    rows
}
fn tell(title: &str, text: &str) {
    let _ = Command::new("notify-send")
        .args(["-a", "Timor", "--", title, text])
        .status();
}
pub fn index() {
    let data = rows();
    let mut cmd = Command::new("rofi");
    let Ok(mut child) = cmd
        .args([
            "-dmenu",
            "-i",
            "-show-icons",
            "-format",
            "i:s",
            "-matching",
            "fuzzy",
            "-p",
            "Поиск",
            "-theme",
            "/usr/share/timor/search.rasi",
            "-mesg",
            "Enter   открыть       Ctrl + Enter   вычислить       Esc   закрыть",
            "-kb-accept-custom",
            "Control+Return",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    else {
        return;
    };
    if let Some(mut out) = child.stdin.take() {
        for (name, icon, _) in &data {
            if writeln!(out, "{name}\0icon\x1f{icon}").is_err() {
                break;
            }
        }
    }
    let Ok(output) = child.wait_with_output() else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let Some((raw, query)) = text.trim().split_once(':') else {
        return;
    };
    let Some((_, _, target)) = raw.parse::<usize>().ok().and_then(|i| data.get(i)) else {
        calculate(query);
        return;
    };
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
            let mut c = Command::new("timor-files");
            if path.is_file() {
                c.arg("--select");
            }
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
    Some(normalized)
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
    tell(
        "Вычисления",
        "Например, 125 × 4 введите как 125*4 или 15 км в м",
    );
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
    fn expressions() {
        assert!(expression("1,5 км в м").unwrap().contains(" to "));
        assert!(expression("12 * (4-1)").is_some());
        for s in ["1;exit", "read(1)", "$(1)", "--file", "km", "1\n2"] {
            assert!(expression(s).is_none());
        }
    }
}
