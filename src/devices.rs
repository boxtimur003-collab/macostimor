//! Only display saved NetworkManager connections and PulseAudio-compatible outputs.
//! Device identifiers are kept separate from translated labels.
use std::process::Command;

fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new("timeout")
        .arg("9")
        .arg(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).replace('\0', ""))
}
fn uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, ch)| {
            if [8, 13, 18, 23].contains(&i) {
                ch == b'-'
            } else {
                ch.is_ascii_hexdigit()
            }
        })
}
fn wifi(rows: &str) -> Vec<(String, String)> {
    rows.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, ':');
            let id = parts.next()?;
            let ty = parts.next()?;
            let name = parts.next()?.trim();
            if uuid(id) && matches!(ty, "802-11-wireless" | "wifi") && !name.is_empty() {
                Some((id.into(), name.into()))
            } else {
                None
            }
        })
        .collect()
}
fn sinks(list: &str) -> Vec<(String, String)> {
    list.split("Sink #")
        .skip(1)
        .filter_map(|block| {
            let prop = |prefix: &str| {
                block
                    .lines()
                    .find_map(|line| line.trim_start().strip_prefix(prefix))
                    .map(str::trim)
            };
            let id = prop("Name:")?;
            if id.is_empty()
                || id.starts_with('-')
                || id.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                return None;
            }
            Some((
                id.into(),
                prop("Description:")
                    .filter(|s| !s.is_empty())
                    .unwrap_or(id)
                    .into(),
            ))
        })
        .collect()
}
pub fn device(key: &str) -> bool {
    matches!(key, "output" | "saved-wifi")
}
pub fn query(key: &str, value: Option<&str>) -> Option<String> {
    let rows = if key == "output" {
        sinks(&run("pactl", &["list", "sinks"])?)
    } else {
        wifi(&run(
            "nmcli",
            &[
                "-t",
                "-e",
                "no",
                "-f",
                "UUID,TYPE,NAME",
                "connection",
                "show",
            ],
        )?)
    };
    if let Some(id) = value {
        if !rows.iter().any(|(key, _)| key == id) {
            return None;
        }
        if key == "output" {
            run("pactl", &["set-default-sink", id])
        } else {
            run("nmcli", &["--wait", "7", "connection", "up", "uuid", id])
        }
    } else {
        let selected = if key == "output" {
            run("pactl", &["get-default-sink"])?
        } else {
            run("nmcli", &["-g", "UUID", "connection", "show", "--active"])?
        };
        let mut result = String::new();
        for (id, caption) in rows {
            let active = selected.lines().any(|v| v.trim() == id);
            let label: String = caption
                .chars()
                .filter(|ch| !ch.is_control())
                .take(32)
                .collect();
            result.push_str(&format!("{}\t{id}\t{label}\n", active as u8));
        }
        Some(result)
    }
}
pub fn selected(data: &str) -> Option<&str> {
    data.lines()
        .find_map(|v| v.strip_prefix("1\t")?.split_once('\t').map(|x| x.0))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn radio_names() {
        let rows=wifi("cce568da-1bb7-4ee2-883a-24ebaf233cad:802-11-wireless:Дом: 5 ГГц\nbda96731-cbae-42ce-ba9f-801295e677ad:ethernet:LAN\ninvalid:wifi:wrong");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].1, "Дом: 5 ГГц");
        assert_eq!(selected("0\tx\tABC\n1\ty\tИмя"), Some("y"));
    }
    #[test]
    fn audio_devices() {
        let rows=sinks("Sink #16\n Name: alsa_output.pci-00\n Description: Встроенные динамики\nSink #17\n Name: --invalid\nSink #18\n Name: bt.3A\n");
        assert_eq!(
            rows,
            vec![
                ("alsa_output.pci-00".into(), "Встроенные динамики".into()),
                ("bt.3A".into(), "bt.3A".into())
            ]
        );
    }
}
