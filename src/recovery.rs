//! Desktop recovery and Live installation. Actions execute outside the GTK thread.
use super::*;
use std::path::Path;
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_init_check(a: Widget, b: Widget) -> i32;
    fn gtk_window_new(t: i32) -> Widget;
    fn gtk_main();
    fn gtk_dialog_new() -> Widget;
    fn gtk_dialog_get_content_area(d: Widget) -> Widget;
    fn gtk_dialog_add_button(d: Widget, name: Str, response: i32) -> Widget;
    fn gtk_dialog_set_default_response(d: Widget, response: i32);
    fn gtk_dialog_run(d: Widget) -> i32;
    fn gtk_widget_destroy(w: Widget);
    fn gtk_accel_group_new() -> Widget;
    fn gtk_window_add_accel_group(win: Widget, a: Widget);
    fn gtk_widget_add_accelerator(
        w: Widget,
        signal: Str,
        group: Widget,
        key: u32,
        mods: u32,
        flags: u32,
    );
    fn gtk_main_quit();
    fn gtk_button_new_with_label(text: Str) -> Widget;
    fn gtk_image_set_pixel_size(img: Widget, n: i32);
    fn gtk_widget_set_sensitive(w: Widget, v: i32);
}
unsafe extern "C" fn close(_: Widget, _: Widget) {
    gtk_main_quit()
}
unsafe fn icon(parent: Widget, name: &str, size: i32) {
    let w = gtk_image_new_from_icon_name(s(name).as_ptr(), 6);
    gtk_image_set_pixel_size(w, size);
    add(parent, w, false);
}
unsafe fn button(row: Widget, tile: &'static Tile, enabled: bool, primary: bool) -> Widget {
    let b = gtk_button_new_with_label(s(tile.0).as_ptr());
    gtk_widget_set_name(b, s(if primary { "pill-on" } else { "pill" }).as_ptr());
    gtk_widget_set_sensitive(b, enabled as i32);
    g_signal_connect_data(
        b,
        s("clicked").as_ptr(),
        clicked,
        (tile as *const Tile).cast_mut().cast(),
        None,
        0,
    );
    add(row, b, false);
    b
}
static INSTALL: Tile = Tile("Проверить…", "", "", &["timor-install"]);
static SAVE: Tile = Tile("Сохранить…", "", "", &["timor-restore", "export"]);
static LOAD: Tile = Tile("Выбрать…", "", "", &["timor-restore", "import"]);
static UNDO: Tile = Tile("Вернуть…", "", "", &["timor-restore", "undo"]);
static FILES: Tile = Tile("Открыть", "", "", &["deja-dup"]);
static ANALYSE: Tile = Tile("Анализ", "", "", &["baobab"]);
static ENERGY: Tile = Tile("Экономия", "", "", &["timor-action", "energy"]);
static NORMAL: Tile = Tile("Баланс", "", "", &["timor-action", "balanced"]);
static LEGACY: Tile = Tile("Файлы .theme", "", "", &["timor-restore", "legacy"]);
unsafe fn row(parent: Widget, symbol: &str, title: &str, detail: &str) -> Widget {
    let line = gtk_box_new(0, 10);
    gtk_widget_set_name(line, s("store-row").as_ptr());
    add(parent, line, false);
    icon(line, symbol, 32);
    let meta = gtk_box_new(1, 3);
    add(line, meta, true);
    label(meta, title, "nav-title");
    label(meta, detail, "tiny");
    line
}
fn status(live: bool, image: bool, installer: bool) -> (&'static str, bool) {
    if !live {
        ("Доступно при загрузке с Live ISO", false)
    } else if !image {
        ("Для установки загрузитесь с полного образа ISO", false)
    } else if !installer {
        ("В этом образе нет установщика", false)
    } else {
        ("Сначала проверьте диски и резервные копии", true)
    }
}
fn live_devices() -> Vec<String> {
    let source = Command::new("findmnt")
        .args(["-rn", "-o", "SOURCE", "--mountpoint", "/run/live/medium"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();
    let path = source.trim();
    if !path.starts_with("/dev/") {
        return vec![];
    }
    Command::new("lsblk")
        .args(["-srno", "KNAME", "--", path])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}
fn disk_rows(output: &str, media: &[String]) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| {
            let mut cols = line.split_whitespace();
            if cols.next()? != "disk" || cols.next()? != "0" {
                return None;
            }
            let name = cols.next()?;
            if ["zram", "ram", "fd", "loop"]
                .iter()
                .any(|prefix| name.starts_with(prefix))
                || media.iter().any(|device| device == name)
            {
                return None;
            }
            let size = cols.next()?;
            let model = cols.collect::<Vec<_>>().join(" ");
            let model: String = model.chars().filter(|c| !c.is_control()).take(38).collect();
            Some(format!("{name}    ·    {size}    {model}"))
        })
        .collect()
}
#[test]
fn writable_disks_only() {
    let rows=disk_rows("disk 0 vda 32G Virtual Drive\ndisk 1 sdb 4G USB\nloop 0 loop1 2G\nrom 0 sr0 1G DVD\ndisk 0 nvme0n1 512G", &[]);
    assert_eq!(rows.len(), 2);
    assert!(rows[0].contains("Virtual Drive") && rows[1].contains("nvme0n1"))
}
#[test]
fn no_install_target_on_live_media_or_memory() {
    let media = vec!["sda1".to_string(), "sda".to_string()];
    let only_virtual = "disk 0 fd0 4K\ndisk 0 zram0 493M\ndisk 0 ram0 32G\ndisk 0 sda 16G Live USB";
    assert!(disk_rows(only_virtual, &media).is_empty());
    let list = format!("{only_virtual}\ndisk 0 vda 32G");
    assert_eq!(disk_rows(&list, &media), disk_rows("disk 0 vda 32G", &[]));
}
// Called by timor-install after verifying the Live medium. No writes or partition selection here.
pub unsafe fn preflight() -> bool {
    if gtk_init_check(null_mut(), null_mut()) == 0 {
        return false;
    }
    load_css();
    let disks = Command::new("lsblk")
        .args(["-dn", "-o", "TYPE,RO,NAME,SIZE,MODEL"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| disk_rows(&String::from_utf8_lossy(&o.stdout), &live_devices()))
        .unwrap_or_default();
    let d = gtk_dialog_new();
    gtk_window_set_title(d, s("Проверка дисков").as_ptr());
    gtk_window_set_icon_name(d, s("drive-harddisk").as_ptr());
    gtk_window_set_position(d, 1);
    gtk_widget_set_name(d, s("file-sheet").as_ptr());
    let body = gtk_box_new(1, 12);
    gtk_container_set_border_width(body, 20);
    gtk_widget_set_size_request(body, 506, -1);
    add(gtk_dialog_get_content_area(d), body, true);
    let firmware = if Path::new("/sys/firmware/efi").is_dir() {
        "UEFI"
    } else {
        "BIOS"
    };
    label(
        body,
        &format!("Перед установкой  ·  {firmware}"),
        "store-title",
    );
    if disks.is_empty() {
        label(
            body,
            "Нет доступных дисков или список не удалось прочитать.",
            "description",
        );
    } else {
        label(
            body,
            "Доступные диски. Проверьте размер и модель перед выбором.",
            "description",
        );
        let list = gtk_box_new(1, 6);
        gtk_widget_set_name(list, s("store-row").as_ptr());
        for drive in &disks {
            label(list, drive, "nav-title")
        }
        if disks.len() > 4 {
            let scroll = settings::scroll(list);
            gtk_widget_set_size_request(scroll, -1, 118);
            add(body, scroll, true);
        } else {
            add(body, list, false)
        }
    }
    let caution = gtk_box_new(1, 5);
    gtk_widget_set_name(caution, s("install-warning").as_ptr());
    add(body, caution, false);
    label(
        caution,
        "Изменение разделов может уничтожить данные",
        "nav-title",
    );
    label(caution,"Сделайте резервную копию и подключите питание.\nДля проверки используйте пустой виртуальный диск.","description");
    label(
        body,
        "Выбор диска и разметка выполняются в мастере Calamares.",
        "tiny",
    );
    let cancel = gtk_dialog_add_button(d, s("Отмена").as_ptr(), -6);
    if !disks.is_empty() {
        gtk_dialog_add_button(d, s("Открыть мастер").as_ptr(), -5);
    }
    gtk_dialog_set_default_response(d, -6);
    gtk_widget_show_all(d);
    gtk_widget_grab_focus(cancel);
    let response = gtk_dialog_run(d);
    gtk_widget_destroy(d);
    response == -5 && !disks.is_empty()
}

pub unsafe fn run() {
    if gtk_init_check(null_mut(), null_mut()) == 0 {
        return;
    }
    load_css();
    let win = gtk_window_new(0);
    let title = "Установка и восстановление";
    gtk_window_set_title(win, s(title).as_ptr());
    gtk_window_set_icon_name(win, s("drive-harddisk").as_ptr());
    gtk_window_set_position(win, 1);
    gtk_window_set_default_size(
        win,
        760,
        (gdk_screen_get_height(gdk_screen_get_default()) - 146).clamp(394, 656),
    );
    let right = settings::header(win, gtk_box_new(0, 0), 120);
    label(right, title, "top-title");
    let page = gtk_box_new(1, 7);
    gtk_widget_set_name(page, s("page").as_ptr());
    gtk_container_set_border_width(page, 20);
    let scroll = settings::scroll(page);
    gtk_widget_set_name(scroll, s("recovery-surface").as_ptr());
    gtk_container_add(win, scroll);
    let live = std::fs::read_to_string("/proc/cmdline")
        .unwrap_or_default()
        .split_whitespace()
        .any(|v| v == "boot=live");
    let medium = Path::new("/run/live/medium");
    let iso = medium.join("live/filesystem.squashfs").is_file()
        && medium.join("pool").is_dir()
        && medium.join("dists").is_dir();
    let (detail, can_install) = status(
        live,
        iso,
        Path::new("/usr/bin/calamares-install-debian").is_file(),
    );
    let hero = gtk_box_new(0, 14);
    gtk_widget_set_name(hero, s("store-hero").as_ptr());
    add(page, hero, false);
    icon(hero, "drive-harddisk", 54);
    let info = gtk_box_new(1, 5);
    add(hero, info, true);
    let mode = if live { "Live" } else { "Система" };
    let firmware = if Path::new("/sys/firmware/efi").exists() {
        "UEFI"
    } else {
        "BIOS"
    };
    label(
        info,
        &format!(
            "Timor OS {}  ·  {mode}  ·  {firmware}",
            env!("CARGO_PKG_VERSION")
        ),
        "store-title",
    );
    label(info, detail, "description");
    let check = button(hero, &INSTALL, can_install, true);
    if can_install {
        let group = gtk_accel_group_new();
        gtk_window_add_accel_group(win, group);
        gtk_widget_add_accelerator(check, s("clicked").as_ptr(), group, b'i' as u32, 4, 0);
        gtk_widget_set_tooltip_text(
            check,
            s("Проверить диски перед установкой  ·  Ctrl+I").as_ptr(),
        );
        g_object_unref(group);
    }
    label(page, "Рабочий стол", "store-section");
    let prefs = row(
        page,
        "preferences-desktop",
        "Копия настроек",
        "Оформление, Dock, виджеты и пункт управления",
    );
    button(prefs, &SAVE, true, false);
    button(prefs, &LOAD, true, false);
    let undo = row(
        page,
        "edit-undo",
        "До последнего восстановления",
        "Локальная копия создаётся перед импортом",
    );
    button(undo, &UNDO, true, false);
    let legacy = row(
        page,
        "preferences-desktop-theme",
        "Оформление из прошлых версий",
        "Экспорт и импорт только темы",
    );
    button(legacy, &LEGACY, true, false);
    label(page, "Данные и питание", "store-section");
    let docs = row(
        page,
        "folder-documents",
        "Документы и фотографии",
        "Резервные копии и восстановление в Déjà Dup",
    );
    button(docs, &ANALYSE, true, false);
    button(docs, &FILES, true, false);
    let power = row(
        page,
        "battery-good",
        "Режим работы",
        "Экономия уменьшает частоту обновления виджетов",
    );
    button(power, &ENERGY, true, false);
    button(power, &NORMAL, true, false);
    label(
        page,
        if live
            && !Command::new("mountpoint")
                .args(["-q", "/home"])
                .status()
                .is_ok_and(|s| s.success())
        {
            "Временный сеанс. Сохраняйте копии на отдельном накопителе."
        } else {
            "Храните резервные копии отдельно от системного диска."
        },
        "tiny",
    );
    g_signal_connect_data(win, s("destroy").as_ptr(), close, null_mut(), None, 0);
    gtk_widget_show_all(win);
    gtk_main()
}
#[test]
fn medium_required() {
    assert!(!status(false, true, true).1);
    assert!(!status(true, false, true).1);
    assert!(!status(true, true, false).1);
    assert!(status(true, true, true).1);
}
