//! Native GTK 3 window, static actions, no resident helper or key logger.
mod card;
mod coast;
mod devices;
mod file_ops;
mod files;
mod grid;
mod layout;
mod orbit;
mod power;
mod preferences;
mod prism;
mod quick;
mod recovery;
mod settings;
mod silk;
mod snapshot;
mod spectrum;
mod store;
mod widgets;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io::{BufWriter, Write};
use std::process::Command;
use std::ptr::null_mut;
type Widget = *mut c_void;
type Str = *const c_char;
fn s(t: &str) -> CString {
    CString::new(t).unwrap()
}

#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_application_new(id: Str, flags: u32) -> Widget;
    fn gtk_application_window_new(app: Widget) -> Widget;
    fn gtk_application_get_active_window(app: Widget) -> Widget;
    fn gtk_window_present(win: Widget);
    fn gtk_box_set_homogeneous(w: Widget, homogeneous: c_int);
    fn gtk_search_entry_new() -> Widget;
    fn gtk_entry_get_text(entry: Widget) -> Str;
    fn gtk_entry_set_text(entry: Widget, text: Str);
    fn gtk_entry_set_placeholder_text(entry: Widget, text: Str);
    fn gtk_widget_set_visible(w: Widget, show: c_int);
    fn gtk_widget_grab_focus(w: Widget);
    fn gtk_scrolled_window_new(h: Widget, v: Widget) -> Widget;
    fn gtk_window_set_title(win: Widget, t: Str);
    fn gtk_window_set_icon_name(win: Widget, t: Str);
    fn gtk_window_set_default_size(win: Widget, w: c_int, h: c_int);
    fn gtk_window_set_position(win: Widget, pos: c_int);
    fn gtk_box_new(orient: c_int, spacing: c_int) -> Widget;
    fn gtk_box_pack_start(b: Widget, child: Widget, expand: c_int, fill: c_int, pad: u32);
    fn gtk_container_add(parent: Widget, child: Widget);
    fn gtk_container_set_border_width(parent: Widget, pad: u32);
    fn gtk_stack_new() -> Widget;
    fn gtk_stack_add_titled(stack: Widget, child: Widget, name: Str, title: Str);
    fn gtk_stack_set_transition_type(stack: Widget, t: c_int);
    fn gtk_widget_set_size_request(w: Widget, x: c_int, y: c_int);
    fn gtk_widget_set_name(w: Widget, name: Str);
    fn gtk_widget_set_tooltip_text(w: Widget, text: Str);
    fn gtk_label_new(text: Str) -> Widget;
    fn gtk_label_set_xalign(w: Widget, x: f32);
    fn gtk_button_new() -> Widget;
    fn gtk_image_new_from_file(path: Str) -> Widget;
    fn gtk_css_provider_load_from_data(
        provider: Widget,
        data: Str,
        length: isize,
        error: Widget,
    ) -> c_int;
    fn gtk_image_new_from_icon_name(name: Str, size: c_int) -> Widget;
    fn gtk_widget_show_all(w: Widget);
    fn gtk_css_provider_new() -> Widget;
    fn gtk_css_provider_load_from_path(p: Widget, path: Str, err: *mut Widget) -> c_int;
    fn gtk_style_context_add_provider_for_screen(screen: Widget, p: Widget, priority: u32);
}
#[cfg_attr(target_os = "linux", link(name = "gio-2.0"))]
extern "C" {
    fn g_application_command_line_get_arguments(cmd: Widget, argc: *mut c_int) -> *mut Str;
    fn g_application_run(app: Widget, argc: c_int, argv: *mut Str) -> c_int;
}
#[cfg_attr(target_os = "linux", link(name = "gdk-3"))]
extern "C" {
    fn gdk_screen_get_default() -> Widget;
    fn gdk_screen_get_height(screen: Widget) -> i32;
}
#[cfg_attr(target_os = "linux", link(name = "gobject-2.0"))]
extern "C" {
    fn g_object_unref(object: Widget);
    fn g_signal_connect_data(
        w: Widget,
        signal: Str,
        callback: unsafe extern "C" fn(Widget, Widget),
        data: Widget,
        notify: Option<unsafe extern "C" fn(Widget, Widget)>,
        flags: u32,
    ) -> std::os::raw::c_ulong;
}
struct Tile(
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);
struct Page(&'static str, &'static str, &'static [Tile]);
static PAGES: &[Page] = &[
    Page(
        "Приложения",
        "Приложения",
        &[
            Tile(
                "Приложения",
                "Win  ·  поиск по имени",
                "timor-grid",
                &["timor-apps"],
            ),
            Tile(
                "Файлы",
                "Win + E  ·  папки и диски",
                "timor-files",
                &["timor-files"],
            ),
            Tile(
                "Видеоплеер",
                "Видео и музыка",
                "timor-video",
                &["celluloid"],
            ),
            Tile("Браузер", "Firefox ESR", "firefox-esr", &["firefox-esr"]),
            Tile(
                "Фотографии",
                "Просмотр изображений",
                "timor-photos",
                &["timor-center", "--photos"],
            ),
            Tile(
                "Заметки",
                "Блокноты и списки",
                "timor-notes",
                &["xfce4-notes"],
            ),
        ],
    ),
    Page(
        "Оформление",
        "Внешний вид",
        &[
            Tile(
                "Берег",
                "Утренний свет",
                "preferences-desktop-wallpaper",
                &["timor-look", "day"],
            ),
            Tile(
                "Сумерки",
                "Берег после заката",
                "weather-clear-night",
                &["timor-look", "night"],
            ),
            Tile(
                "Светлая тема",
                "Светлые окна и Dock",
                "weather-clear",
                &["timor-look", "light"],
            ),
            Tile(
                "Тёмная тема",
                "Тёмные окна и Dock",
                "weather-clear-night",
                &["timor-look", "dark"],
            ),
            Tile(
                "Dock",
                "Размер и поведение",
                "preferences-desktop",
                &["timor-center", "--dock"],
            ),
            Tile(
                "Свой фон",
                "Выбрать изображение",
                "image-x-generic",
                &["timor-look", "choose"],
            ),
        ],
    ),
    Page(
        "Персонализация",
        "Персонализация",
        &[
            Tile(
                "Автоматически",
                "Смена темы утром и вечером",
                "weather-clear-night",
                &["timor-look", "auto"],
            ),
            Tile(
                "Призма",
                "Абстрактный фон",
                "preferences-desktop-wallpaper",
                &["timor-look", "prism"],
            ),
            Tile(
                "Цвет акцента",
                "Выделение и кнопки",
                "applications-graphics",
                &["timor-look", "accent"],
            ),
            Tile(
                "Эффекты",
                "Тени и размытие",
                "preferences-desktop-effects",
                &["timor-effects"],
            ),
            Tile(
                "Столы",
                "Работа, дом и досуг",
                "preferences-desktop-workspaces",
                &["xfwm4-workspace-settings"],
            ),
            Tile(
                "Профиль",
                "Внешний вид и сеанс",
                "avatar-default",
                &["timor-profile"],
            ),
        ],
    ),
    Page(
        "Устройства",
        "Подключения и устройства",
        &[
            Tile(
                "Сеть",
                "Wi-Fi и Ethernet",
                "network-wireless",
                &["nm-connection-editor"],
            ),
            Tile(
                "Bluetooth",
                "Аксессуары и гарнитуры",
                "bluetooth",
                &["blueman-manager"],
            ),
            Tile(
                "Звук",
                "Громкость и микрофон",
                "audio-volume-high",
                &["pavucontrol"],
            ),
            Tile(
                "Экраны",
                "Масштаб и разрешение",
                "video-display",
                &["xfce4-display-settings"],
            ),
            Tile(
                "Клавиатура",
                "Раскладки и сочетания",
                "input-keyboard",
                &["xfce4-keyboard-settings"],
            ),
            Tile(
                "Визуализатор",
                "Музыка и спектр  ·  Win + J",
                "timor-spectrum",
                &["timor-center", "--spectrum"],
            ),
            Tile(
                "Мышь",
                "Указатель и тачпад",
                "input-mouse",
                &["xfce4-mouse-settings"],
            ),
        ],
    ),
    Page(
        "Инструменты",
        "Инструменты",
        &[
            Tile("Поиск", "Win + Пробел", "system-search", &["timor-search"]),
            Tile(
                "Календарь",
                "События и напоминания",
                "timor-calendar",
                &["orage"],
            ),
            Tile(
                "Калькулятор",
                "Вычисления",
                "accessories-calculator",
                &["galculator"],
            ),
            Tile(
                "Запись экрана",
                "Видео и звук",
                "media-record",
                &["simplescreenrecorder"],
            ),
            Tile(
                "Снимок",
                "Выбрать область",
                "camera-photo",
                &["xfce4-screenshooter", "-r"],
            ),
            Tile(
                "Буфер обмена",
                "Включить историю",
                "edit-paste",
                &["timor-action", "clipboard"],
            ),
        ],
    ),
    Page(
        "Управление",
        "Управление",
        &[
            Tile(
                "Быстрые настройки",
                "Win + A",
                "timor-control",
                &["timor-control"],
            ),
            Tile(
                "Приложения",
                "Магазин и обновления",
                "timor-store",
                &["timor-center", "--store"],
            ),
            Tile(
                "Хранилище",
                "Объём папок и файлов",
                "drive-harddisk",
                &["baobab"],
            ),
            Tile(
                "Автозагрузка",
                "Вход и восстановление",
                "preferences-system-session",
                &["xfce4-session-settings"],
            ),
            Tile(
                "Уведомления",
                "Журнал и режим тишины",
                "preferences-desktop-notification",
                &["xfce4-notifyd-config"],
            ),
            Tile(
                "Об этом ПК",
                "Дисплей, память и графика",
                "computer",
                &["timor-action", "about"],
            ),
        ],
    ),
    Page(
        "Система",
        "Система и сеанс",
        &[
            Tile(
                "Все настройки",
                "Параметры Xfce",
                "preferences-system",
                &["xfce4-settings-manager"],
            ),
            Tile(
                "Питание",
                "Батарея и яркость",
                "battery",
                &["xfce4-power-manager-settings"],
            ),
            Tile(
                "Мониторинг",
                "Память и процессы",
                "utilities-system-monitor",
                &["xfce4-taskmanager"],
            ),
            Tile(
                "Терминал",
                "Командная строка",
                "utilities-terminal",
                &["xfce4-terminal"],
            ),
            Tile(
                "Заблокировать",
                "Пароль на этот сеанс",
                "system-lock-screen",
                &["timor-lock"],
            ),
            Tile(
                "Завершение работы",
                "Выключить или перезапустить",
                "system-shutdown",
                &["timor-center", "--power"],
            ),
        ],
    ),
    Page(
        "Параметры",
        "Дополнительно",
        &[
            Tile(
                "Переключить Wi-Fi",
                "Радиомодуль",
                "network-wireless",
                &["timor-action", "wifi"],
            ),
            Tile(
                "Переключить Bluetooth",
                "Адаптер",
                "bluetooth",
                &["timor-action", "bluetooth"],
            ),
            Tile(
                "Передать файл",
                "По Bluetooth",
                "document-send",
                &["blueman-sendto"],
            ),
            Tile(
                "VPN",
                "Подключения",
                "network-vpn",
                &["nm-connection-editor"],
            ),
            Tile(
                "Экономия заряда",
                "Меньше движения",
                "battery-low",
                &["timor-action", "energy"],
            ),
            Tile(
                "Сбалансированный",
                "Обычный режим",
                "battery-good",
                &["timor-action", "balanced"],
            ),
            Tile(
                "Производительность",
                "Если доступно",
                "battery-full",
                &["timor-action", "performance"],
            ),
            Tile(
                "Установка и восстановление",
                "Резервные копии  ·  Win + R",
                "document-save-as",
                &["timor-restore"],
            ),
            Tile(
                "Тёплый свет",
                "Включить или выключить",
                "weather-clear-night",
                &["timor-action", "night"],
            ),
            Tile(
                "Виджеты",
                "Галерея  ·  Win + W",
                "preferences-desktop",
                &["timor-widgets"],
            ),
            Tile(
                "Не беспокоить",
                "Переключить",
                "notifications-disabled",
                &["timor-action", "focus"],
            ),
            Tile(
                "Заставка",
                "Блокировка экрана",
                "system-lock-screen",
                &["xfce4-screensaver-preferences"],
            ),
            Tile(
                "Шёлк",
                "Тёплый графит",
                "preferences-desktop-wallpaper",
                &["timor-look", "silk"],
            ),
        ],
    ),
];
static COLORS: [(&str, &str); 5] = [
    ("Синий", "#176def"),
    ("Графит", "#536171"),
    ("Бирюза", "#087d76"),
    ("Лаванда", "#7652cc"),
    ("Коралл", "#c84b38"),
];
static ACCENTS: [Tile; 5] = [
    Tile("Синий", "", "", &["timor-look", "accent", "0"]),
    Tile("Графит", "", "", &["timor-look", "accent", "1"]),
    Tile("Бирюза", "", "", &["timor-look", "accent", "2"]),
    Tile("Лаванда", "", "", &["timor-look", "accent", "3"]),
    Tile("Коралл", "", "", &["timor-look", "accent", "4"]),
];
unsafe fn accents(page: Widget) {
    let accents = gtk_box_new(0, 10);
    gtk_container_set_border_width(accents, 12);
    let caption = gtk_label_new(s("Цвет акцента").as_ptr());
    gtk_label_set_xalign(caption, 0.0);
    add(accents, caption, true);
    for (i, tile) in ACCENTS.iter().enumerate() {
        let button = gtk_button_new();
        gtk_widget_set_tooltip_text(button, s(tile.0).as_ptr());
        gtk_widget_set_name(button, s(&format!("ink{i}")).as_ptr());
        g_signal_connect_data(
            button,
            s("clicked").as_ptr(),
            clicked,
            tile as *const Tile as Widget,
            None,
            0,
        );
        add(accents, button, false);
    }
    add(page, accents, false);
}
unsafe extern "C" fn clicked(_: Widget, data: Widget) {
    // GObject only holds pointers into the static tile table.
    let tile: &'static Tile = &*(data.cast::<Tile>());
    if tile.3.len() == 3 && tile.3[1] == "accent" {
        if let Some((_, color)) = tile.3[2].parse::<usize>().ok().and_then(|i| COLORS.get(i)) {
            let css = gtk_css_provider_new();
            let text = s(&format!(
                "#sidebar #selected {{background:{color};color:white;}}"
            ));
            gtk_css_provider_load_from_data(css, text.as_ptr(), -1, null_mut());
            gtk_style_context_add_provider_for_screen(gdk_screen_get_default(), css, 650);
            g_object_unref(css);
        }
    }
    // Keep the GTK event loop responsive and reap every short-lived child.
    std::thread::spawn(move || {
        let result = Command::new(tile.3[0]).args(&tile.3[1..]).status();
        if result.is_err() {
            let _ = Command::new("notify-send")
                .args(["-a", "Timor", "Не удалось открыть приложение", tile.0])
                .status();
        }
    });
}
struct Search {
    normal: Widget,
    results: Widget,
    empty: Widget,
    sections: Vec<(String, Widget, Widget)>,
    rows: Vec<(&'static Tile, Widget)>,
}

fn normalized(input: &str) -> String {
    input
        .to_lowercase()
        .replace('ё', "е")
        .replace(['-', '‑'], "")
}
fn section_matches(terms: &str, text: &str) -> bool {
    let q = normalized(text);
    !q.trim().is_empty() && q.split_whitespace().all(|w| terms.contains(w))
}
#[test]
fn preference_search() {
    for (n, q) in [
        (8, "док положение"),
        (8, "пункт управления"),
        (5, "яркость"),
        (10, "громкость"),
        (11, "Раскладка"),
        (3, "экономия заряда"),
    ] {
        assert!(section_matches(&preferences::search_terms(n, ""), q), "{q}");
    }
    assert!(!section_matches(
        &preferences::search_terms(5, "Дисплеи"),
        "громкость"
    ));
}
fn matches(tile: &Tile, query: &str) -> bool {
    let haystack = normalized(&format!("{} {} {}", tile.0, tile.1, tile.3.join(" ")));
    normalized(query)
        .split_whitespace()
        .all(|word| haystack.contains(word))
}
unsafe fn query(entry: Widget) -> String {
    CStr::from_ptr(gtk_entry_get_text(entry))
        .to_string_lossy()
        .trim()
        .to_owned()
}
unsafe extern "C" fn filter(entry: Widget, data: Widget) {
    let ui = &*data.cast::<Search>();
    let text = query(entry);
    let searching = !text.is_empty();
    let mut found = false;
    for (name, button, _) in &ui.sections {
        let show = searching && section_matches(name, &text);
        gtk_widget_set_visible(*button, show as c_int);
        found |= show;
    }
    for &(tile, button) in &ui.rows {
        let show = searching && matches(tile, &text);
        gtk_widget_set_visible(button, show as c_int);
        found |= show;
    }
    gtk_widget_set_visible(ui.empty, (!found) as c_int);
    gtk_widget_set_visible(ui.normal, (!searching) as c_int);
    gtk_widget_set_visible(ui.results, searching as c_int);
}
unsafe extern "C" fn release_search(data: Widget, _: Widget) {
    drop(Box::from_raw(data.cast::<Search>()));
}
unsafe extern "C" fn clear_search(entry: Widget, _: Widget) {
    gtk_entry_set_text(entry, s("").as_ptr());
}
unsafe extern "C" fn open_result(entry: Widget, data: Widget) {
    let text = query(entry);
    if text.is_empty() {
        return;
    }
    let ui = &*data.cast::<Search>();
    if let Some((_, _, btn)) = ui
        .sections
        .iter()
        .find(|(name, _, _)| section_matches(name, &text))
    {
        settings::activate_link(*btn);
        return;
    }
    if let Some(tile) = PAGES
        .iter()
        .flat_map(|p| p.2.iter())
        .find(|t| matches(t, &text))
    {
        clicked(null_mut(), tile as *const Tile as Widget);
    }
}
unsafe fn add(box_: Widget, child: Widget, fill: bool) {
    gtk_box_pack_start(box_, child, fill as i32, 1, 0);
}
unsafe fn label(parent: Widget, text: &str, style: &str) {
    let w = gtk_label_new(s(text).as_ptr());
    gtk_label_set_xalign(w, 0.0);
    gtk_widget_set_name(w, s(style).as_ptr());
    add(parent, w, false);
}
#[cfg_attr(target_os = "linux", link(name = "glib-2.0"))]
extern "C" {
    fn g_strfreev(args: *mut Str);
}
// Forward a deep link even when Settings already owns the session bus name.
unsafe extern "C" fn open_settings(app: Widget, line: Widget, _: Widget) -> c_int {
    let mut argc = 0;
    let args = g_application_command_line_get_arguments(line, &mut argc);
    let dock = argc == 2 && CStr::from_ptr(*args.add(1)).to_bytes() == b"dock";
    g_strfreev(args);
    activate(app, dock);
    0
}
unsafe fn desktop() {
    let id = if std::env::args().nth(1).as_deref() == Some("--widgets") {
        "org.timor.Gallery"
    } else {
        "org.timor.Center"
    };
    const HANDLES_COMMAND_LINE: u32 = 1 << 3;
    let app = gtk_application_new(s(id).as_ptr(), HANDLES_COMMAND_LINE);
    type Open = unsafe extern "C" fn(Widget, Widget, Widget) -> c_int;
    let callback = std::mem::transmute::<Open, unsafe extern "C" fn(Widget, Widget)>(open_settings);
    g_signal_connect_data(
        app,
        s("command-line").as_ptr(),
        callback,
        null_mut(),
        None,
        0,
    );
    let mut argv = [c"timor-center".as_ptr(), std::ptr::null(), std::ptr::null()];
    if std::env::args().nth(1).as_deref() == Some("--dock") {
        argv[1] = c"dock".as_ptr();
    }
    let status = g_application_run(
        app,
        if argv[1].is_null() { 1 } else { 2 },
        argv.as_mut_ptr(),
    );
    g_object_unref(app);
    if status != 0 {
        std::process::exit(status);
    }
}
unsafe fn activate(app: Widget, dock: bool) {
    let existing = gtk_application_get_active_window(app);
    if !existing.is_null() {
        if dock {
            settings::show_dock(existing)
        }
        gtk_window_present(existing);
        return;
    }
    load_css();
    let win = gtk_application_window_new(app);
    gtk_window_set_default_size(
        win,
        824,
        (gdk_screen_get_height(gdk_screen_get_default()) - 146).clamp(440, 760),
    );
    let gallery = std::env::args().nth(1).as_deref() == Some("--widgets");
    gtk_window_set_title(
        win,
        s(if gallery {
            "Галерея виджетов"
        } else {
            "Системные настройки"
        })
        .as_ptr(),
    );
    gtk_window_set_position(win, 1);
    gtk_window_set_icon_name(win, s("timor-settings").as_ptr());
    settings::fill(win, dock);
}
unsafe fn load_css() {
    let css = gtk_css_provider_new();
    if gtk_css_provider_load_from_path(css, s("/usr/share/timor/center.css").as_ptr(), null_mut())
        != 0
    {
        gtk_style_context_add_provider_for_screen(gdk_screen_get_default(), css, 620);
    }
    g_object_unref(css);
    let density = gtk_css_provider_new();
    settings::set_density(density, settings::density() as f64);
    gtk_style_context_add_provider_for_screen(gdk_screen_get_default(), density, 630);
    g_object_unref(density);
}
fn background(theme: &str) -> std::io::Result<()> {
    let mut out = BufWriter::new(std::io::stdout().lock());
    let (w, h) = (1920, 1080);
    let pixels = match theme {
        "silk" => silk::render(w, h),
        "prism" => prism::wallpaper(w, h),
        _ => coast::render(w, h, theme == "night"),
    };
    write!(out, "P6\n{w} {h}\n255\n")?;
    for pixel in pixels {
        out.write_all(&pixel.to_be_bytes()[1..])?;
    }
    out.flush()
}
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--silk") => background("silk").unwrap(),
        Some("--prism") => background("prism").unwrap(),
        Some("--day") => background("day").unwrap(),
        Some("--night") => background("night").unwrap(),
        Some("--desktop-widgets") => unsafe { widgets::run() },
        Some("--power") => unsafe { power::run() },
        Some("--control") => unsafe { quick::run() },
        Some("--preflight") => {
            if !unsafe { recovery::preflight() } {
                std::process::exit(1);
            }
        }
        Some("--recovery") => unsafe { recovery::run() },
        Some(mode @ ("--save-desktop" | "--restore-desktop" | "--undo-desktop")) => {
            if let Err(e) = snapshot::run(mode, std::env::args_os().nth(2)) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("--spectrum") => unsafe { spectrum::run() },
        Some("--store") => unsafe { store::run(false) },
        Some("--updates") => unsafe { store::run(true) },
        Some("--files") => unsafe { files::run() },
        Some("--photos") => unsafe { files::photos::run() },
        Some("--grid") => grid::run(),
        Some("--menu") => unsafe { quick::system_menu() },
        Some("--about") => unsafe { quick::about() },
        Some("--index") => orbit::index(),
        Some("--compute") => orbit::compute(),
        Some("--check") => {
            for p in PAGES {
                assert!(!p.0.is_empty() && !p.1.is_empty() && !p.2.is_empty());
                for t in p.2 {
                    assert!(
                        std::env::var_os("PATH")
                            .is_some_and(|paths| std::env::split_paths(&paths)
                                .any(|d| d.join(t.3[0]).is_file())),
                        "Missing {}",
                        t.3[0]
                    );
                }
            }
        }
        _ => unsafe { desktop() },
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wall() {
        let pixels = prism::wallpaper(320, 180);
        assert_eq!(pixels.len(), 57600);
        assert_ne!(pixels[0], pixels[40000]);
    }
    #[test]
    fn search_settings() {
        let tiles = PAGES.iter().flat_map(|p| p.2.iter()).collect::<Vec<_>>();
        let find = |q: &str| {
            tiles
                .iter()
                .filter(|t| matches(t, q))
                .map(|t| t.0)
                .collect::<Vec<_>>()
        };
        assert!(find("wifi").contains(&"Сеть"));
        assert_eq!(find("темная тема"), ["Тёмная тема"]);
        assert_eq!(find("ЗВУК микРо"), ["Звук"]);
        assert!(find("qzx-no-result").is_empty());
    }
    #[test]
    fn pages() {
        assert_eq!(PAGES.len(), 8);
        for page in PAGES {
            assert!(!page.2.is_empty());
            for t in page.2 {
                assert!(!t.3.is_empty());
            }
        }
    }
}
