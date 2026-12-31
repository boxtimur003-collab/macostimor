//! Desktop recovery and Live installation. Actions execute outside the GTK thread.
use super::*;
use std::path::Path;
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_init_check(a: Widget, b: Widget) -> i32;
    fn gtk_window_new(t: i32) -> Widget;
    fn gtk_main();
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
    gtk_container_add(win, settings::scroll(page));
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
