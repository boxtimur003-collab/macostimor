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
