//! Store data and process boundaries. No network request on startup.
use std::collections::BTreeMap;
use std::process::Command;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RUNS: &str = "https://github.com/boxtimur003-collab/macostimor/actions";
pub const PAGE: usize = 16;
pub type Apps = BTreeMap<String, App>;

#[derive(Debug)]
pub struct App {
    pub name: String,
    pub detail: String,
    pub version: String,
    pub terms: String,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Missing,
    Ready,
    Other,
    Unavailable,
}
pub struct Local {
    pub installed: Apps,
    pub source: Source,
    pub persistent: bool,
    pub free: String,
}
pub struct Release {
    pub message: String,
    pub link: String,
    pub available: bool,
}
pub struct Updates {
    pub system: Option<Release>,
    pub apps: Option<Apps>,
}

pub fn valid_id(id: &str) -> bool {
    id.len() <= 255
        && id.split('.').count() >= 3
        && id.split('.').all(|part| {
            let mut bytes = part.bytes();
            bytes
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
                && bytes.all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        })
}

fn parse(raw: &str) -> Apps {
    let mut result = Apps::new();
    for line in raw.lines() {
        let mut parts = line.split('\t').map(str::trim);
        let Some(id) = parts.next().filter(|id| valid_id(id)) else {
            continue;
        };
        let field = |v: &str| {
            v.chars()
                .filter(|c| !c.is_control())
                .take(220)
                .collect::<String>()
        };
        let name = field(parts.next().filter(|s| !s.is_empty()).unwrap_or(id));
        let version = field(parts.next().unwrap_or_default());
        let detail = field(parts.next().unwrap_or_default());
        let terms = crate::normalized(&format!("{id} {name} {detail}"));
        result.entry(id.to_owned()).or_insert(App {
            name,
            version,
            detail,
            terms,
        });
    }
    result
}
pub fn search<'a>(apps: &'a Apps, q: &str) -> Vec<(&'a String, &'a App)> {
    let q = crate::normalized(q);
    let mut filtered: Vec<_> = apps
        .iter()
        .filter(|(_, a)| q.split_whitespace().all(|word| a.terms.contains(word)))
        .collect();
    filtered.sort_by_cached_key(|(_, a)| {
        let name = crate::normalized(&a.name);
        (!name.starts_with(&q), name)
    });
    filtered
}
fn read(seconds: &str, cmd: &str, args: &[&str]) -> Option<String> {
    let output = Command::new("timeout")
        .args(["-k", "2", seconds, cmd])
        .args(args)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).replace('\0', ""))
}
fn source(data: &str) -> Source {
    for row in data.lines() {
        if let Some(("flathub", url)) = row.split_once('\t') {
            return match url.trim().trim_end_matches('/') {
                "https://dl.flathub.org/repo" | "https://flathub.org/repo" => Source::Ready,
                _ => Source::Other,
            };
        }
    }
    Source::Missing
}
const FIELDS: &str = "--columns=application,name,version,description";
pub fn local() -> Local {
    let entries = read("8", "flatpak", &["list", "--user", "--app", FIELDS]);
    let source = if entries.is_none() {
        Source::Unavailable
    } else {
        read("8", "flatpak", &["remotes", "--user", "--columns=name,url"])
            .as_deref()
            .map(source)
            .unwrap_or(Source::Unavailable)
    };
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".into());
    let free = read("3", "df", &["-h", "--output=avail", "--", &home])
        .and_then(|s| s.lines().nth(1).map(|s| s.trim().to_owned()))
        .unwrap_or_else(|| "—".into());
    let live = std::fs::read_to_string("/proc/cmdline")
        .unwrap_or_default()
        .split_whitespace()
        .any(|w| w == "boot=live");
    let persistent = !live || read("2", "mountpoint", &["-q", "/home"]).is_some();
    Local {
        source,
        free,
        persistent,
        installed: parse(entries.as_deref().unwrap_or_default()),
    }
}
pub fn catalogue() -> Option<Apps> {
    read(
        "55",
        "flatpak",
        &["remote-ls", "--user", "--app", FIELDS, "flathub"],
    )
    .map(|raw| parse(&raw))
    .filter(|apps| !apps.is_empty())
}
fn version(raw: &str) -> Option<[u32; 3]> {
    let mut n = raw.split('.');
    let result = [
        n.next()?.parse().ok()?,
        n.next()?.parse().ok()?,
        n.next()?.parse().ok()?,
    ];
    n.next().is_none().then_some(result)
}
fn release(raw: &str, current: &str) -> Option<Release> {
    let mut fields = raw.split_whitespace();
    let v = fields.next()?;
    let run = fields.next()?.parse::<u64>().ok()?;
    let artifact = fields.next()?.parse::<u64>().ok()?;
    if run == 0 || fields.next().is_some() {
        return None;
    }
    let newer = version(v)? > version(current)?;
    let available = artifact != 0;
    let message = if !available {
        format!("Сборка {v}  ·  Срок хранения ISO истёк")
    } else if newer {
        format!("Доступна версия {v}")
    } else if v == current {
        format!("Установлена актуальная версия {v}")
    } else {
        format!("Последняя проверенная версия — {v}")
    };
    let link = if available {
        format!("{RUNS}/runs/{run}/artifacts/{artifact}")
    } else {
        format!("{RUNS}/runs/{run}")
    };
    Some(Release {
        message,
        link,
        available,
    })
}
pub fn check() -> Updates {
    let worker = std::thread::spawn(|| {
        read(
            "32",
            "python3",
            &["-I", "-c", include_str!("../../scripts/live_version.py")],
        )
        .and_then(|out| release(&out, VERSION))
    });
    let apps = read(
        "55",
        "flatpak",
        &["remote-ls", "--user", "--app", "--updates", FIELDS],
    )
    .map(|raw| parse(&raw));
    Updates {
        apps,
        system: worker.join().ok().flatten(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_identity() {
        for id in [
            "org.gimp.GIMP",
            "io.github.Example_App",
            "com.example.App-one",
        ] {
            assert!(valid_id(id));
        }
        for id in [
            "--user",
            "bad.name",
            "a..b",
            "a.b.c\n",
            "a.b.c;ls",
            "-d.e.f",
            "a.b.c/path",
        ] {
            assert!(!valid_id(id));
        }
        assert_eq!(
            source("flathub\thttps://dl.flathub.org/repo/\n"),
            Source::Ready
        );
        assert_eq!(
            source("flathub\thttps://example.org/repo/\n"),
            Source::Other
        );
        assert_eq!(source("other\turl"), Source::Missing);
    }
    #[test]
    fn results() {
        let apps=parse("org.a.One\tТекст\t1.1\tРедактор заметок\norg.b.Two\tВторой\t2\tтекст\norg.a.One\tПовтор\t3\nbad\tTest\n");
        assert_eq!(apps.len(), 2);
        assert_eq!(search(&apps, "ТЕКСТ")[0].1.name, "Текст");
        assert_eq!(search(&apps, "текст заметок").len(), 1);
        assert!(search(&apps, "zzzz").is_empty());
    }
    #[test]
    fn versions() {
        assert!(release("0.10.0 33 12", "0.9.0")
            .unwrap()
            .message
            .contains("Доступна"));
        let old = release("0.7.0 1 0", "0.8.0").unwrap();
        assert!(!old.available && !old.link.contains("artifacts"));
        assert!(release("0.8.0 12 link", "0.7.0").is_none());
        assert!(release("0.8.0 123 9", "0.8.0")
            .unwrap()
            .link
            .ends_with("/runs/123/artifacts/9"));
    }
}
