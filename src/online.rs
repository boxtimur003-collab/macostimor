//! Updates from GitHub Releases of the repository this EXE was built from.
use crate::updates::{has_version, newer, numbers, sha256, VERSION};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{channel, Receiver},
};

/// Fixed at build time. GitHub Actions sets GITHUB_REPOSITORY ("owner/name").
pub const REPOSITORY: Option<&str> = match option_env!("TIMOR_REPOSITORY") {
    Some(r) => Some(r),
    None => option_env!("GITHUB_REPOSITORY"),
};
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub enum Event {
    /// Newer release: version, download address and SHA-256.
    Checked(Result<Option<(String, String, String)>, String>),
    Downloaded(Result<(String, PathBuf), String>),
}

// curl.exe is part of Windows 10 (1803 and later) and Windows 11.
fn curl(url: &str, seconds: &str, output: Option<&Path>) -> Result<Vec<u8>, String> {
    let root = std::env::var_os("SystemRoot").ok_or("Не найдена папка Windows")?;
    let mut cmd = Command::new(PathBuf::from(root).join("System32").join("curl.exe"));
    cmd.args(["--fail", "--silent", "--location"])
        .args(["--proto", "=https", "--proto-redir", "=https"])
        .args(["--connect-timeout", "10", "--max-time", seconds])
        .args(["--max-filesize", "134217728"])
        .args(["--user-agent", &format!("Timor/{VERSION}")]);
    if let Some(file) = output {
        cmd.arg("--output").arg(file);
    }
    let out = cmd
        .arg(url)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(format!(
            "Ошибка сети (curl {})",
            out.status.code().unwrap_or(-1)
        ))
    }
}

type Found = (String, String, String);

fn parse(json: &[u8], repo: &str) -> Result<Option<Found>, String> {
    let release: serde_json::Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let tag = release["tag_name"].as_str().ok_or("У выпуска нет тега")?;
    let version = tag.strip_prefix('v').unwrap_or(tag);
    if numbers(version).is_none() {
        return Err(format!("Неверный тег выпуска: {tag}"));
    }
    if !newer(version) {
        return Ok(None);
    }
    let prefix = format!("https://github.com/{repo}/releases/download/").to_lowercase();
    let asset = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"] == "Timor.exe")
        .ok_or("В выпуске нет файла Timor.exe")?;
    let url = asset["browser_download_url"]
        .as_str()
        .filter(|u| u.to_lowercase().starts_with(&prefix))
        .ok_or("Файл выпуска не из этого репозитория")?;
    let hash = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64)
        .ok_or("GitHub не сообщил SHA-256 файла")?;
    Ok(Some((
        version.to_owned(),
        url.to_owned(),
        hash.to_lowercase(),
    )))
}

pub fn check() -> Option<Receiver<Event>> {
    let repo = REPOSITORY?;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let result = curl(&url, "30", None).and_then(|json| parse(&json, repo));
        let _ = tx.send(Event::Checked(result));
    });
    Some(rx)
}

fn fetch(folder: &Path, version: &str, url: &str, hash: &str) -> Result<(String, PathBuf), String> {
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let part = folder.join(format!("Timor-{version}.part"));
    let file = folder.join(format!("Timor-{version}.exe"));
    let result = curl(url, "300", Some(&part)).and_then(|_| {
        let data = fs::read(&part).map_err(|e| e.to_string())?;
        if sha256(&data) != hash {
            return Err("Файл повреждён: SHA-256 не совпадает".into());
        }
        if !has_version(&data, version) {
            return Err("Версия файла не совпадает с тегом выпуска".into());
        }
        fs::rename(&part, &file).map_err(|e| e.to_string())
    });
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result.map(|_| (version.to_owned(), file))
}

pub fn download(folder: PathBuf, version: String, url: String, hash: String) -> Receiver<Event> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(Event::Downloaded(fetch(&folder, &version, &url, &hash)));
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_answer() {
        let hash = "a".repeat(64);
        let answer = |tag: &str, url: &str| {
            format!(
                r#"{{"tag_name":"{tag}","assets":[{{"name":"Timor.exe","digest":"sha256:{hash}","browser_download_url":"{url}"}}]}}"#
            )
        };
        let good = "https://github.com/Me/Timor/releases/download/v99.0.0/Timor.exe";
        let found = parse(answer("v99.0.0", good).as_bytes(), "me/timor").unwrap();
        assert_eq!(found, Some(("99.0.0".into(), good.into(), hash.clone())));
        assert_eq!(
            parse(answer("v0.0.1", good).as_bytes(), "me/timor"),
            Ok(None)
        );
        let other = "https://github.com/other/Timor/releases/download/v99.0.0/Timor.exe";
        assert!(parse(answer("v99.0.0", other).as_bytes(), "me/timor").is_err());
        assert!(parse(answer("latest", good).as_bytes(), "me/timor").is_err());
    }
}
