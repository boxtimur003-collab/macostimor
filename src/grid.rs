//! Rofi supplies the grid and keyboard navigation. Applications are resolved by
//! stable ID on selection so a package change cannot shift a numeric index.
use super::*;
use std::io::{self, Write};
use std::process::Stdio;

struct Shortcut(
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);
static FIRST: &[Shortcut] = &[
    Shortcut(
        "Файлы",
        "timor-files",
        "папки документы files finder",
        &["timor-files"],
    ),
    Shortcut(
        "Firefox",
        "firefox-esr",
        "браузер интернет web",
        &["firefox-esr"],
    ),
    Shortcut("Заметки", "timor-notes", "notes", &["xfce4-notes"]),
    Shortcut("Календарь", "timor-calendar", "orage calendar", &["orage"]),
    Shortcut(
        "Фото",
        "timor-photos",
        "фотографии снимки photos",
        &["timor-center", "--photos"],
    ),
    Shortcut(
        "Плеер",
        "timor-video",
        "celluloid музыка видео video music",
        &["celluloid"],
    ),
    Shortcut(
        "Калькулятор",
        "timor-calc",
        "galculator счёт calculator",
        &["galculator"],
    ),
    Shortcut(
        "Редактор",
        "timor-edit",
        "текст mousepad блокнот",
        &["mousepad"],
    ),
    Shortcut(
        "Архивы",
        "timor-zip",
        "engrampa zip распаковать",
        &["engrampa"],
    ),
    Shortcut(
        "Терминал",
        "timor-term",
        "terminal консоль",
        &["xfce4-terminal"],
    ),
    Shortcut(
        "Визуализатор",
        "timor-spectrum",
        "звук спектр visualizer",
        &["timor-center", "--spectrum"],
    ),
    Shortcut(
        "Магазин",
        "timor-store",
        "приложения flatpak store",
        &["timor-center", "--store"],
    ),
    Shortcut(
        "Настройки",
        "timor-settings",
        "системные settings",
        &["timor-center"],
    ),
    Shortcut(
        "Виджеты",
        "timor-widget",
        "рабочий стол widgets",
        &["timor-widgets"],
    ),
    Shortcut(
        "Управление",
        "timor-control",
        "пункт управления wi-fi bluetooth",
        &["timor-control"],
    ),
    Shortcut(
        "Поиск",
        "timor-find",
        "найти spotlight search",
        &["timor-search"],
    ),
    Shortcut(
        "Обновления",
        "timor-update",
        "версия updates",
        &["timor-center", "--updates"],
    ),
    Shortcut(
        "Восстановление",
        "timor-repair",
        "установка копия откат backup",
        &["timor-restore"],
    ),
];
#[repr(C)]
struct List {
    data: Widget,
    next: *mut List,
    prev: *mut List,
}
#[cfg_attr(target_os = "linux", link(name = "gio-2.0"))]
extern "C" {
    fn g_app_info_get_all() -> *mut List;
    fn g_app_info_should_show(app: Widget) -> i32;
    fn g_app_info_get_id(app: Widget) -> Str;
    fn g_app_info_get_display_name(app: Widget) -> Str;
    fn g_app_info_get_executable(app: Widget) -> Str;
    fn g_app_info_get_icon(app: Widget) -> Widget;
    fn g_icon_to_string(icon: Widget) -> *mut c_char;
    fn g_desktop_app_info_get_filename(app: Widget) -> Str;
}
#[cfg_attr(target_os = "linux", link(name = "glib-2.0"))]
extern "C" {
    fn g_list_free(l: *mut List);
}
unsafe fn text(p: Str) -> String {
    if p.is_null() {
        return String::new();
    }
    CStr::from_ptr(p).to_string_lossy().into_owned()
}
fn clean(t: &str) -> bool {
    !t.trim().is_empty() && !t.chars().any(char::is_control)
}
fn builtin(id: &str, exe: &str) -> bool {
    let bin = exe.rsplit('/').next().unwrap_or("");
    matches!(
        id,
        "timor-apps.desktop"
            | "timor-archive.desktop"
            | "timor-search.desktop"
            | "timor-control.desktop"
            | "rofi.desktop"
            | "rofi-theme-selector.desktop"
            | "picom.desktop"
            | "plank.desktop"
            | "calamares-install-debian.desktop"
    ) || (id.starts_with("timor-") && bin == "timor-center" && id != "timor-power.desktop")
        || FIRST.iter().any(|a| a.3[0] == bin && bin != "timor-center")
}
struct Entry {
    name: String,
    icon: String,
    id: String,
    path: String,
}
unsafe fn installed(app: Widget) -> Option<Entry> {
    if g_app_info_should_show(app) == 0 {
        return None;
    }
    let id = text(g_app_info_get_id(app));
    let name = text(g_app_info_get_display_name(app));
    if !id.ends_with(".desktop") {
        return None;
    }
    let path = text(g_desktop_app_info_get_filename(app));
    if !clean(&name)
        || !clean(&id)
        || !clean(&path)
        || !path.starts_with('/')
        || builtin(&id, &text(g_app_info_get_executable(app)))
    {
        return None;
    }
    let mut icon = String::new();
    let gicon = g_app_info_get_icon(app);
    if !gicon.is_null() {
        let ptr = g_icon_to_string(gicon);
        icon = text(ptr);
        files::g_free(ptr.cast());
    }
    if !clean(&icon) || icon.starts_with('.') {
        icon = "timor-grid".into()
    }
    Some(Entry {
        name,
        icon,
        id,
        path,
    })
}
fn catalog() -> Vec<Entry> {
    let mut apps = Vec::new();
    // The list and the returned GAppInfo instances are owned by this caller.
    unsafe {
        let head = g_app_info_get_all();
        let mut cur = head;
        while !cur.is_null() {
            let app = (*cur).data;
            if let Some(item) = installed(app) {
                apps.push(item)
            }
            g_object_unref(app);
            cur = (*cur).next;
        }
        g_list_free(head);
    }
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}
fn item(name: &str, icon: &str, meta: &str, id: &str) -> String {
    format!(
        "{name}\0icon\x1f{icon}\x1fmeta\x1f{meta} {}\x1finfo\x1f{id}",
        orbit::alternate(name)
    )
}
fn list(mut out: impl Write) -> io::Result<()> {
    writeln!(out, "\0no-custom\x1ftrue")?;
    for (n, a) in FIRST.iter().enumerate() {
        writeln!(out, "{}", item(a.0, a.1, a.2, &format!("main:{n}")))?;
    }
    out.flush()?;
    for a in catalog() {
        writeln!(
            out,
            "{}",
            item(&a.name, &a.icon, &a.id, &format!("app:{}", a.id))
        )?;
    }
    Ok(())
}
fn resolve(info: &str) -> Option<Command> {
    if let Some(key) = info.strip_prefix("main:") {
        let args = FIRST.get(key.parse::<usize>().ok()?)?.3;
        let mut c = Command::new(args[0]);
        c.args(&args[1..]);
        Some(c)
    } else {
        let id = info.strip_prefix("app:")?;
        let a = catalog().into_iter().find(|a| a.id == id)?;
        let mut c = Command::new("gio");
        c.arg("launch").arg(a.path);
        Some(c)
    }
}
pub fn run() {
    match std::env::var("ROFI_RETV").as_deref() {
        Ok("0") | Err(_) => {
            let _ = list(BufWriter::new(io::stdout().lock()));
        }
        Ok("1") => {
            let info = std::env::var("ROFI_INFO").unwrap_or_default();
            if let Some(mut cmd) = resolve(&info) {
                // Rofi waits for EOF. Never pass its pipes on to the application.
                if cmd
                    .env_remove("ROFI_RETV")
                    .env_remove("ROFI_INFO")
                    .env_remove("ROFI_DATA")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .is_ok()
                {
                    return;
                }
            }
            let _ = Command::new("notify-send")
                .args([
                    "Приложения",
                    "Не удалось запустить программу. Откройте меню заново.",
                ])
                .status();
        }
        _ => {}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_grid() {
        assert_eq!(FIRST.len(), 18);
        for (i, a) in FIRST.iter().enumerate() {
            assert_eq!(resolve(&format!("main:{i}")).unwrap().get_program(), a.3[0]);
            assert!(FIRST[..i].iter().all(|b| b.0 != a.0));
            assert!(clean(a.0) && clean(a.1) && clean(a.2));
        }
        assert!(item("Файлы", "folder", "files", "main:0").contains("afqks"));
    }
    #[test]
    fn only_known_targets() {
        for value in ["main:100", "main:-2", "main:0 extra", "echo text", ""] {
            assert!(resolve(value).is_none())
        }
        assert!(!clean("A\x1finfo") && !clean("one\ntwo"));
        assert!(builtin("org.xfce.mousepad.desktop", "/usr/bin/mousepad"));
        assert!(!builtin("org.example.desktop", "/bin/example"));
    }
}
