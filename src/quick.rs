use super::*;
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_init_check(a: Widget, b: Widget) -> i32;
    fn gtk_window_new(t: i32) -> Widget;
    fn gtk_button_new_with_label(t: Str) -> Widget;
    fn gtk_window_move(w: Widget, x: i32, y: i32);
    fn gtk_window_set_resizable(w: Widget, v: i32);
    fn gtk_window_set_decorated(w: Widget, v: i32);
    fn gtk_window_set_skip_taskbar_hint(w: Widget, v: i32);
    fn gtk_window_set_keep_above(w: Widget, v: i32);
    fn gtk_accel_group_new() -> Widget;
    fn gtk_window_add_accel_group(win: Widget, a: Widget);
    fn gtk_widget_add_accelerator(
        button: Widget,
        signal: Str,
        group: Widget,
        key: u32,
        mods: u32,
        flags: u32,
    );
    fn gtk_scale_new_with_range(orient: i32, min: f64, max: f64, step: f64) -> Widget;
    fn gtk_scale_set_digits(w: Widget, n: i32);
    fn gtk_scale_set_draw_value(w: Widget, show: i32);
    fn gtk_range_get_value(w: Widget) -> f64;
    fn gtk_range_set_value(w: Widget, val: f64);
    fn gtk_main();
    fn gtk_main_quit();
}
#[cfg_attr(target_os = "linux", link(name = "gdk-3"))]
extern "C" {
    fn gdk_screen_get_width(screen: Widget) -> i32;
}
#[cfg_attr(target_os = "linux", link(name = "glib-2.0"))]
extern "C" {
    fn g_timeout_add(ms: u32, cb: unsafe extern "C" fn(Widget) -> i32, data: Widget) -> u32;
    fn g_source_remove(id: u32) -> i32;
}
fn visible(key: &str) -> bool {
    std::fs::read_to_string(layout::dir().join(key))
        .map(|v| v.trim() != "false")
        .unwrap_or(true)
}
unsafe extern "C" fn refresh(_: Widget, data: Widget) {
    let rows = &*data.cast::<Vec<(usize, Widget)>>();
    preferences::visit(rows, false);
}
unsafe extern "C" fn drop_rows(data: Widget, _: Widget) {
    drop(Box::from_raw(data.cast::<Vec<(usize, Widget)>>()));
}
struct Slider {
    light: bool,
    level: u8,
    timer: u32,
}
unsafe extern "C" fn apply(data: Widget) -> i32 {
    let s = &mut *data.cast::<Slider>();
    s.timer = 0;
    let level = format!("{}%", s.level);
    let mut cmd = if s.light {
        let mut cmd = Command::new("brightnessctl");
        cmd.args(["-c", "backlight", "set", &level]);
        cmd
    } else {
        let mut cmd = Command::new("pactl");
        cmd.args(["set-sink-volume", "@DEFAULT_SINK@", &level]);
        cmd
    };
    std::thread::spawn(move || {
        let _ = cmd.status();
    });
    0
}
unsafe extern "C" fn release(data: Widget, _: Widget) {
    let slider = Box::from_raw(data.cast::<Slider>());
    if slider.timer != 0 {
        g_source_remove(slider.timer);
    }
}
unsafe extern "C" fn slide(w: Widget, data: Widget) {
    let s = &mut *data.cast::<Slider>();
    s.level = gtk_range_get_value(w).round() as u8;
    if s.timer != 0 {
        g_source_remove(s.timer);
    }
    s.timer = g_timeout_add(72, apply, data);
}
pub(super) unsafe fn scale(col: Widget, name: &str, light: bool, level: f64) {
    let row = gtk_box_new(0, 12);
    add(col, row, false);
    label(row, name, "value");
    let w = gtk_scale_new_with_range(0, if light { 5. } else { 0. }, 100., 1.);
    gtk_scale_set_digits(w, 0);
    gtk_scale_set_draw_value(w, 1);
    gtk_range_set_value(w, level);
    let v = Box::new(Slider {
        light,
        level: 0,
        timer: 0,
    });
    g_signal_connect_data(
        w,
        s("value-changed").as_ptr(),
        slide,
        Box::into_raw(v).cast(),
        Some(release),
        0,
    );
    gtk_widget_set_size_request(w, 150, -1);
    add(row, w, true);
}
unsafe extern "C" fn close(_: Widget, _: Widget) {
    gtk_main_quit();
}
unsafe extern "C" fn run_action(_: Widget, data: Widget) {
    let command = CStr::from_ptr(data.cast()).to_string_lossy();
    let mut parts = command.split_whitespace();
    if let Some(cmd) = parts.next() {
        if cmd == "playerctl" {
            if let Ok(mut child) = Command::new(cmd).args(parts).spawn() {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            return;
        }
        let _ = Command::new(cmd).args(parts).spawn();
    }
    gtk_main_quit();
}
unsafe extern "C" fn free_string(data: Widget, _: Widget) {
    drop(CString::from_raw(data.cast()));
}
unsafe fn actions(col: Widget, items: &[(&str, &str)]) {
    let row = gtk_box_new(0, 8);
    gtk_box_set_homogeneous(row, 1);
    add(col, row, false);
    for &(caption, cmd) in items {
        let btn = gtk_button_new_with_label(s(caption).as_ptr());
        g_signal_connect_data(
            btn,
            s("clicked").as_ptr(),
            run_action,
            s(cmd).into_raw().cast(),
            Some(free_string),
            0,
        );
        add(row, btn, true);
    }
}
pub unsafe fn run() {
    if gtk_init_check(null_mut(), null_mut()) == 0 {
        return;
    }
    load_css();
    let win = gtk_window_new(0);
    gtk_widget_set_name(win, s("controls-window").as_ptr());
    gtk_window_set_resizable(win, 0);
    gtk_window_set_decorated(win, 0);
    gtk_window_set_keep_above(win, 1);
    gtk_window_set_skip_taskbar_hint(win, 1);
    gtk_window_set_title(win, s("Пункт управления").as_ptr());
    gtk_window_move(
        win,
        (gdk_screen_get_width(gdk_screen_get_default()) - 410).max(0),
        42,
    );
    let col = gtk_box_new(1, 11);
    gtk_widget_set_name(col, s("quick").as_ptr());
    settings::transparent(win);
    gtk_container_set_border_width(col, 17);
    let sc = settings::scroll(col);
    gtk_container_add(win, sc);
    gtk_window_set_default_size(
        win,
        394,
        (gdk_screen_get_height(gdk_screen_get_default()) - 100).clamp(280, 620),
    );
    gtk_widget_set_size_request(col, 350, -1);
    let row = gtk_box_new(0, 8);
    add(col, row, false);
    let title = gtk_label_new(s("Пункт управления").as_ptr());
    gtk_widget_set_name(title, s("heading").as_ptr());
    gtk_label_set_xalign(title, 0.0);
    add(row, title, true);
    let reload = gtk_button_new_with_label(s("Обновить").as_ptr());
    gtk_widget_set_tooltip_text(reload, s("Обновить показания · F5").as_ptr());
    add(row, reload, false);
    let x = gtk_button_new_with_label(s("×").as_ptr());
    add(row, x, false);
    g_signal_connect_data(x, s("clicked").as_ptr(), close, null_mut(), None, 0);
    let ag = gtk_accel_group_new();
    gtk_window_add_accel_group(win, ag);
    gtk_widget_add_accelerator(x, s("clicked").as_ptr(), ag, 0xff1b, 0, 1);
    gtk_widget_add_accelerator(reload, s("clicked").as_ptr(), ag, 0xffc2, 0, 1);
    g_object_unref(ag);
    let mut rows = Vec::new();
    if visible("panel-radio") {
        rows.extend(preferences::panel(col, &["wifi", "bt", "connected"]));
    }
    if visible("panel-focus") {
        rows.extend(preferences::panel(col, &["night", "focus"]));
    }
    rows.extend(preferences::panel(col, &["brightness", "volume", "mute"]));
    if visible("panel-power") {
        rows.extend(preferences::panel(col, &["battery", "profile"]));
    }
    if visible("panel-media") {
        actions(
            col,
            &[
                ("Пред.", "playerctl previous"),
                ("▶ / Ⅱ", "playerctl play-pause"),
                ("След.", "playerctl next"),
                ("Спектр", "timor-center --spectrum"),
            ],
        );
    }
    actions(
        col,
        &[
            ("Виджеты", "timor-widgets"),
            ("Настройки", "timor-center"),
            ("Блокировка", "timor-lock"),
        ],
    );
    preferences::visit(&rows, true);
    g_signal_connect_data(
        reload,
        s("clicked").as_ptr(),
        refresh,
        Box::into_raw(Box::new(rows)).cast(),
        Some(drop_rows),
        0,
    );
    g_signal_connect_data(win, s("destroy").as_ptr(), close, null_mut(), None, 0);
    gtk_widget_show_all(win);
    gtk_main();
}

#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_window_close(win: Widget);
    fn gtk_separator_new(orientation: i32) -> Widget;
}
unsafe extern "C" fn lost_focus(win: Widget, _event: Widget, _data: Widget) -> i32 {
    gtk_window_close(win);
    0
}
unsafe extern "C" fn escape(win: Widget, event: Widget, _data: Widget) -> i32 {
    let mut key = 0;
    gdk_event_get_keyval(event, &mut key);
    if key == 0xff1b {
        gtk_window_close(win);
        return 1;
    }
    0
}
#[cfg_attr(target_os = "linux", link(name = "gdk-3"))]
extern "C" {
    fn gdk_event_get_keyval(event: Widget, key: *mut u32) -> i32;
}
unsafe fn present(win: Widget, popup: bool) {
    type Callback = unsafe extern "C" fn(Widget, Widget, Widget) -> i32;
    for (signal, cb) in [
        ("key-press-event", escape as Callback),
        ("focus-out-event", lost_focus as Callback),
    ] {
        if !popup && signal == "focus-out-event" {
            continue;
        }
        g_signal_connect_data(
            win,
            s(signal).as_ptr(),
            std::mem::transmute::<Callback, unsafe extern "C" fn(Widget, Widget)>(cb),
            null_mut(),
            None,
            0,
        );
    }
    g_signal_connect_data(win, c"destroy".as_ptr(), close, null_mut(), None, 0);
    gtk_widget_show_all(win);
    gtk_window_present(win);
    gtk_main();
}
fn session(cmdline: &str, home: bool) -> &'static str {
    if !cmdline.split_whitespace().any(|v| v == "boot=live") {
        return "Установленная система";
    }
    if home {
        "Live · /home на отдельном томе"
    } else if cmdline.split_whitespace().any(|v| v == "persistence") {
        "Live · том /home не подключён"
    } else {
        "Live · временный сеанс"
    }
}
fn current_session() -> &'static str {
    let cmd = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let mounts = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    session(
        &cmd,
        mounts
            .lines()
            .any(|l| l.split_ascii_whitespace().nth(4) == Some("/home")),
    )
}
#[test]
fn live_session() {
    assert_eq!(
        session("quiet boot=live nopersistence", false),
        "Live · временный сеанс"
    );
    assert!(session("boot=live persistence", false).contains("не подключён"));
    assert!(session("boot=live persistence", true).contains("отдельном"));
    assert_eq!(session("quiet", true), "Установленная система");
}
pub unsafe fn system_menu() {
    if gtk_init_check(null_mut(), null_mut()) == 0 {
        return;
    }
    load_css();
    let win = gtk_window_new(0);
    settings::transparent(win);
    gtk_window_set_title(win, s("Системное меню").as_ptr());
    gtk_widget_set_name(win, c"controls-window".as_ptr());
    gtk_window_set_decorated(win, 0);
    gtk_window_set_keep_above(win, 1);
    gtk_window_set_skip_taskbar_hint(win, 1);
    gtk_window_set_resizable(win, 0);
    gtk_window_move(win, 8, 36);
    let col = gtk_box_new(1, 1);
    gtk_widget_set_name(col, c"system-menu".as_ptr());
    gtk_widget_set_size_request(col, 298, -1);
    gtk_container_add(win, col);
    label(col, current_session(), "session-caption");
    for (i, (name, key, cmd, icon)) in [
        (
            "Об этом компьютере",
            "",
            "timor-center --about",
            "computer-symbolic",
        ),
        (
            "Системные настройки",
            "Win + I",
            "timor-center",
            "preferences-system-symbolic",
        ),
        (
            "Рабочий стол и Dock",
            "Win + B",
            "timor-center --dock",
            "video-display-symbolic",
        ),
        ("Виджеты", "Win + W", "timor-widgets", "view-grid-symbolic"),
        (
            "Магазин приложений",
            "",
            "timor-center --store",
            "system-software-install-symbolic",
        ),
        (
            "Обновления",
            "Win + U",
            "timor-center --updates",
            "view-refresh-symbolic",
        ),
        (
            "Восстановление",
            "Win + R",
            "timor-restore",
            "document-revert-symbolic",
        ),
        (
            "Заблокировать",
            "Win + L",
            "timor-lock",
            "system-lock-screen-symbolic",
        ),
        (
            "Завершение работы…",
            "",
            "timor-center --power",
            "system-shutdown-symbolic",
        ),
    ]
    .iter()
    .enumerate()
    {
        if matches!(i, 1 | 4 | 7) {
            add(col, gtk_separator_new(0), false)
        }
        let b = gtk_button_new();
        let row = gtk_box_new(0, 10);
        gtk_container_add(b, row);
        add(
            row,
            gtk_image_new_from_icon_name(s(icon).as_ptr(), 1),
            false,
        );
        label(row, name, "menu-title");
        add(row, gtk_box_new(0, 0), true);
        label(row, key, "tiny");
        g_signal_connect_data(
            b,
            c"clicked".as_ptr(),
            run_action,
            s(cmd).into_raw().cast(),
            Some(free_string),
            0,
        );
        add(col, b, false);
    }
    present(win, true);
}
pub unsafe fn about() {
    if gtk_init_check(null_mut(), null_mut()) == 0 {
        return;
    }
    load_css();
    let win = gtk_window_new(0);
    gtk_window_set_title(win, s("Об этом компьютере").as_ptr());
    gtk_window_set_position(win, 1);
    gtk_window_set_icon_name(win, c"computer".as_ptr());
    gtk_window_set_default_size(
        win,
        528,
        (gdk_screen_get_height(gdk_screen_get_default()) - 130).clamp(360, 550),
    );
    let header = settings::header(win, gtk_box_new(0, 0), 115);
    label(header, "Об этом компьютере", "top-title");
    let col = gtk_box_new(1, 12);
    gtk_widget_set_name(col, c"about-surface".as_ptr());
    gtk_container_set_border_width(col, 18);
    gtk_container_add(win, settings::scroll(col));
    let hero = gtk_box_new(0, 16);
    add(col, hero, false);
    add(
        hero,
        gtk_image_new_from_file(c"/usr/share/backgrounds/timor/thumb-night.png".as_ptr()),
        false,
    );
    let info = gtk_box_new(1, 7);
    add(hero, info, true);
    label(
        info,
        concat!("Timor OS ", env!("CARGO_PKG_VERSION")),
        "about-name",
    );
    label(info, "Debian 13   ·   x86-64", "description");
    label(info, current_session(), "title");
    let rows = preferences::panel(
        col,
        &[
            "device",
            "cpu",
            "memory",
            "graphics",
            "resolution",
            "kernel",
            "profile",
        ],
    );
    preferences::visit(&rows, true);
    actions(
        col,
        &[
            ("Обновления", "timor-center --updates"),
            ("Восстановление", "timor-restore"),
        ],
    );
    present(win, false);
}
