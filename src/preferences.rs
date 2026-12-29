//! Load only the settings currently visible. Device commands never block GTK.
use super::*;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
type Choices = &'static [(&'static str, &'static str)];
const BOOL: Choices = &[("false", "Выкл."), ("true", "Вкл.")];
struct Preference(usize, &'static str, &'static str, Choices);
static ITEMS: &[Preference] = &[
    Preference(0, "wifi", "Wi-Fi", BOOL),
    Preference(0, "connected", "Подключено", &[]),
    Preference(1, "bt", "Bluetooth", BOOL),
    Preference(2, "connected", "Активные подключения", &[]),
    Preference(3, "battery", "Заряд", &[]),
    Preference(
        3,
        "profile",
        "Режим питания",
        &[
            ("power-saver", "Экономия заряда"),
            ("balanced", "Обычный"),
            ("performance", "Производительность"),
        ],
    ),
    Preference(4, "device", "Модель", &[]),
    Preference(4, "cpu", "Процессор", &[]),
    Preference(4, "memory", "Оперативная память", &[]),
    Preference(4, "session", "Система", &[]),
    Preference(4, "remember", "Запоминать открытые приложения", BOOL),
    Preference(5, "resolution", "Разрешение", &[]),
    Preference(
        5,
        "dpi",
        "Размер интерфейса",
        &[
            ("96", "100 %"),
            ("108", "112,5 %"),
            ("120", "125 %"),
            ("144", "150 %"),
        ],
    ),
    Preference(5, "night", "Тёплый свет", BOOL),
    Preference(
        7,
        "effects",
        "Эффекты",
        &[
            ("normal", "Тени"),
            ("glass", "Стекло"),
            ("quiet", "Меньше движения"),
        ],
    ),
    Preference(
        8,
        "dock",
        "Значки в Dock",
        &[
            ("39", "39 пикс."),
            ("44", "44 пикс."),
            ("50", "50 пикс."),
            ("58", "58 пикс."),
            ("66", "66 пикс."),
        ],
    ),
    Preference(8, "zoom", "Увеличение при наведении", BOOL),
    Preference(
        8,
        "hide",
        "Скрывать Dock",
        &[
            ("intelligent", "Если мешает"),
            ("auto", "Всегда"),
            ("none", "Никогда"),
        ],
    ),
    Preference(
        8,
        "spaces",
        "Рабочие столы",
        &[("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5")],
    ),
    Preference(9, "focus", "Не беспокоить", BOOL),
    Preference(10, "volume", "Громкость", &[]),
    Preference(5, "brightness", "Яркость", &[]),
    Preference(10, "mute", "Выключить звук", BOOL),
    Preference(
        11,
        "keyboard",
        "Смена раскладки",
        &[
            ("alt_shift_toggle", "Alt + Shift"),
            ("ctrl_shift_toggle", "Ctrl + Shift"),
            ("caps_toggle", "Caps Lock"),
        ],
    ),
    Preference(
        12,
        "pointer",
        "Размер указателя",
        &[
            ("16", "Малый"),
            ("24", "Обычный"),
            ("32", "Крупный"),
            ("48", "Очень крупный"),
        ],
    ),
    Preference(
        12,
        "double",
        "Двойной щелчок",
        &[("250", "Быстрый"), ("400", "Обычный"), ("600", "Медленный")],
    ),
    Preference(15, "saver", "Экранная заставка", BOOL),
];
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_widget_set_sensitive(w: Widget, on: i32);
    fn gtk_widget_get_parent(w: Widget) -> Widget;
    fn gtk_label_set_text(w: Widget, t: Str);
    fn gtk_label_set_ellipsize(w: Widget, mode: i32);
    fn gtk_combo_box_text_new() -> Widget;
    fn gtk_combo_box_text_append_text(w: Widget, t: Str);
    fn gtk_combo_box_get_active(w: Widget) -> i32;
    fn gtk_combo_box_set_active(w: Widget, id: i32);
    fn gtk_switch_new() -> Widget;
    fn gtk_switch_set_active(w: Widget, active: i32);
    fn gtk_expander_new(text: Str) -> Widget;
}
#[cfg_attr(target_os = "linux", link(name = "gobject-2.0"))]
extern "C" {
    fn g_object_ref(w: Widget) -> Widget;
}
#[cfg_attr(target_os = "linux", link(name = "glib-2.0"))]
extern "C" {
    fn g_timeout_add(ms: u32, cb: unsafe extern "C" fn(Widget) -> i32, data: Widget) -> u32;
}
struct Task {
    rx: Receiver<(String, bool)>,
    widget: Widget,
    index: usize,
    initial: bool,
}
fn query(key: &str, change: Option<&str>) -> Option<String> {
    let mut cmd = Command::new("timeout");
    cmd.args([
        "4",
        "timor-setting",
        if change.is_some() { "set" } else { "get" },
        key,
    ]);
    if let Some(value) = change {
        cmd.arg(value);
    }
    let out = cmd.output().ok()?;
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .replace('\0', "")
    })
}
unsafe fn request(w: Widget, i: usize, change: Option<&'static str>) {
    gtk_widget_set_sensitive(w, 0);
    let (tx, rx) = channel();
    let pref = &ITEMS[i];
    std::thread::spawn(move || {
        let success = change.is_none() || query(pref.1, change).is_some();
        let value = query(pref.1, None).unwrap_or_default();
        let failed = !success || change.is_some_and(|v| v != value);
        if failed {
            let _ = Command::new("notify-send")
                .args([
                    pref.2,
                    "Параметр не применён. Проверьте устройство или права доступа.",
                ])
                .status();
        }
        let _ = tx.send((value, failed));
    });
    let t = Box::new(Task {
        rx,
        widget: g_object_ref(w),
        index: i,
        initial: change.is_none(),
    });
    g_timeout_add(65, complete, Box::into_raw(t).cast());
}
unsafe extern "C" fn complete(p: Widget) -> i32 {
    let task = &*p.cast::<Task>();
    let (val, failed) = match task.rx.try_recv() {
        Ok(r) => r,
        Err(TryRecvError::Empty) => return 1,
        _ => (String::new(), true),
    };
    let t = Box::from_raw(p.cast::<Task>());
    let w = t.widget;
    let i = t.index;
    let spec = &ITEMS[i];
    let choices = spec.3;
    if !gtk_widget_get_parent(w).is_null() {
        let id = choices.iter().position(|v| v.0 == val);
        let tip = if failed {
            "Изменение не применено"
        } else if val.is_empty() {
            "Нет данных"
        } else if choices.is_empty() {
            &val
        } else {
            spec.2
        };
        gtk_widget_set_tooltip_text(w, s(tip).as_ptr());
        if matches!(spec.1, "volume" | "brightness") {
            if t.initial {
                if let Ok(level) = val.parse::<f64>() {
                    quick::scale(w, spec.2, spec.1 == "brightness", level.min(100.));
                    gtk_widget_show_all(w)
                } else {
                    label(w, "Недоступно", "description");
                    gtk_widget_show_all(w)
                }
            }
            gtk_widget_set_sensitive(w, 1);
        } else if choices.is_empty() {
            gtk_label_set_text(w, s(if val.is_empty() { "—" } else { &val }).as_ptr());
            gtk_widget_set_sensitive(w, 1)
        } else if choices == BOOL {
            gtk_switch_set_active(w, (val == "true") as i32);
            if t.initial {
                let cb: unsafe extern "C" fn(Widget, i32, Widget) -> i32 = switch;
                g_signal_connect_data(
                    w,
                    s("state-set").as_ptr(),
                    std::mem::transmute::<
                        unsafe extern "C" fn(Widget, i32, Widget) -> i32,
                        unsafe extern "C" fn(Widget, Widget),
                    >(cb),
                    i as Widget,
                    None,
                    0,
                );
            }
            gtk_widget_set_sensitive(w, id.is_some() as i32);
        } else {
            gtk_combo_box_set_active(w, id.map_or(-1, |i| i as i32));
            if t.initial {
                g_signal_connect_data(w, s("changed").as_ptr(), combo, i as Widget, None, 0);
            }
            gtk_widget_set_sensitive(w, 1);
        }
    }
    g_object_unref(w);
    0
}
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_widget_get_sensitive(w: Widget) -> i32;
}
unsafe extern "C" fn switch(w: Widget, on: i32, data: Widget) -> i32 {
    if gtk_widget_get_sensitive(w) != 0 {
        request(
            w,
            data as usize,
            Some(if on == 0 { "false" } else { "true" }),
        )
    }
    0
}
unsafe extern "C" fn combo(w: Widget, data: Widget) {
    if gtk_widget_get_sensitive(w) == 0 {
        return;
    }
    let i = data as usize;
    if let Some(&(v, _)) = ITEMS[i].3.get(gtk_combo_box_get_active(w) as usize) {
        request(w, i, Some(v))
    }
}
pub unsafe fn create(page: Widget, n: usize) -> Vec<(usize, Widget)> {
    let mut items = Vec::new();
    if !ITEMS.iter().any(|item| item.0 == n) {
        return items;
    }
    let group = gtk_box_new(1, 0);
    gtk_widget_set_name(group, s("group").as_ptr());
    add(page, group, false);
    for (i, pref) in ITEMS.iter().enumerate().filter(|(_, v)| v.0 == n) {
        let line = gtk_box_new(0, 12);
        gtk_widget_set_name(line, s("setting-row").as_ptr());
        add(group, line, false);
        let slider = matches!(pref.1, "volume" | "brightness");
        if !slider {
            label(line, pref.2, "title");
        }
        let w = if slider {
            gtk_box_new(1, 0)
        } else if pref.3.is_empty() {
            let value = gtk_label_new(s("…").as_ptr());
            gtk_label_set_xalign(value, 1.);
            gtk_label_set_ellipsize(value, 3);
            gtk_widget_set_name(value, s("description").as_ptr());
            value
        } else {
            add(line, gtk_box_new(0, 0), true);
            if pref.3 == BOOL {
                gtk_switch_new()
            } else {
                let c = gtk_combo_box_text_new();
                for &(_, label) in pref.3 {
                    gtk_combo_box_text_append_text(c, s(label).as_ptr())
                }
                c
            }
        };
        add(line, w, pref.3.is_empty());
        gtk_widget_set_sensitive(w, 0);
        items.push((i, w))
    }
    items
}
pub unsafe fn advanced(page: Widget, group: Widget) {
    let exp = gtk_expander_new(s("Дополнительные параметры").as_ptr());
    gtk_container_add(exp, group);
    add(page, exp, false);
}
pub unsafe fn visit(rows: &[(usize, Widget)], first: bool) {
    for &(i, w) in rows {
        if !first && matches!(ITEMS[i].1, "volume" | "brightness") {
            continue;
        }
        if first || gtk_widget_get_sensitive(w) != 0 || ITEMS[i].3 == BOOL {
            request_visit(w, i, first)
        }
    }
}
unsafe fn request_visit(w: Widget, i: usize, first: bool) {
    // Re-reading a page must not connect a second handler.
    if first {
        request(w, i, None);
        return;
    }
    let (rx_send, rx) = channel();
    gtk_widget_set_sensitive(w, 0);
    std::thread::spawn(move || {
        let _ = rx_send.send((query(ITEMS[i].1, None).unwrap_or_default(), false));
    });
    let t = Box::new(Task {
        rx,
        widget: g_object_ref(w),
        index: i,
        initial: false,
    });
    g_timeout_add(65, complete, Box::into_raw(t).cast());
}
#[test]
fn preference_ids() {
    let b = include_str!("../bin/timor-setting");
    for pref in ITEMS {
        assert!(b.contains(pref.1));
        assert!(pref.0 < 17);
        assert!(pref
            .3
            .iter()
            .all(|(value, name)| !value.is_empty() && !name.is_empty()))
    }
}
