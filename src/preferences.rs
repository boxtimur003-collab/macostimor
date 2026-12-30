//! Load only the settings currently visible. Device commands never block GTK.
use super::*;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
type Choices = &'static [(&'static str, &'static str)];
const BOOL: Choices = &[("false", "Выкл."), ("true", "Вкл.")];
struct Preference(usize, &'static str, &'static str, Choices);
static ITEMS: &[Preference] = &[
    Preference(0, "wifi", "Wi-Fi", BOOL),
    Preference(0, "saved-wifi", "Сохранённая сеть", &[]),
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
    Preference(
        8,
        "edge",
        "Положение Dock",
        &[("left", "Слева"), ("bottom", "Снизу"), ("right", "Справа")],
    ),
    Preference(8, "pinned", "Только закреплённые приложения", BOOL),
    Preference(8, "zoom", "Увеличение при наведении", BOOL),
    Preference(
        8,
        "magnification",
        "Масштаб при наведении",
        &[
            ("110", "110 %"),
            ("126", "126 %"),
            ("150", "150 %"),
            ("175", "175 %"),
        ],
    ),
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
    Preference(8, "panel-radio", "Wi-Fi и Bluetooth", BOOL),
    Preference(8, "panel-focus", "Фокус и тёплый свет", BOOL),
    Preference(8, "panel-power", "Аккумулятор и питание", BOOL),
    Preference(8, "panel-media", "Кнопки плеера", BOOL),
    Preference(9, "focus", "Не беспокоить", BOOL),
    Preference(10, "output", "Вывод звука", &[]),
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
    fn gtk_combo_box_text_append(w: Widget, id: Str, value: Str);
    fn gtk_combo_box_text_remove_all(w: Widget);
    fn gtk_combo_box_get_active_id(w: Widget) -> Str;
    fn gtk_widget_destroy(w: Widget);
    fn gtk_container_foreach(
        w: Widget,
        callback: unsafe extern "C" fn(Widget, Widget),
        data: Widget,
    );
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
    fn g_object_get_data(w: Widget, k: Str) -> Widget;
    fn g_object_set_data(w: Widget, k: Str, v: Widget);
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
    if devices::device(key) {
        return devices::query(key, change);
    }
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
unsafe fn request(w: Widget, i: usize, change: Option<String>, initial: bool) {
    if !g_object_get_data(w, s("timor-busy").as_ptr()).is_null() {
        return;
    }
    g_object_set_data(w, s("timor-busy").as_ptr(), w);
    gtk_widget_set_sensitive(w, 0);
    let (tx, rx) = channel();
    let pref = &ITEMS[i];
    std::thread::spawn(move || {
        let success = change.is_none() || query(pref.1, change.as_deref()).is_some();
        let value = query(pref.1, None).unwrap_or_default();
        let actual = if devices::device(pref.1) {
            devices::selected(&value).unwrap_or("")
        } else {
            value.as_str()
        };
        let failed = !success || change.as_deref().is_some_and(|v| v != actual);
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
        initial,
    });
    g_timeout_add(65, complete, Box::into_raw(t).cast());
}
unsafe extern "C" fn remove_child(child: Widget, _: Widget) {
    gtk_widget_destroy(child)
}
unsafe extern "C" fn device_change(w: Widget, data: Widget) {
    if gtk_widget_get_sensitive(w) == 0 {
        return;
    }
    let id = gtk_combo_box_get_active_id(w);
    if !id.is_null() {
        request(
            w,
            data as usize,
            Some(CStr::from_ptr(id).to_string_lossy().to_string()),
            false,
        )
    }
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
    g_object_set_data(w, s("timor-busy").as_ptr(), null_mut());
    let spec = &ITEMS[i];
    let choices = spec.3;
    if !gtk_widget_get_parent(w).is_null() {
        let id = choices.iter().position(|v| v.0 == val);
        let tip = if failed {
            "Изменение не применено"
        } else if val.is_empty() {
            "Нет данных"
        } else if devices::device(spec.1) {
            spec.2
        } else if choices.is_empty() {
            &val
        } else {
            spec.2
        };
        gtk_widget_set_tooltip_text(w, s(tip).as_ptr());
        if devices::device(spec.1) {
            gtk_combo_box_text_remove_all(w);
            let mut selected = 0;
            let mut count = 0;
            let empty = if val.is_empty() {
                "Нет доступных устройств"
            } else {
                "Выбрать…"
            };
            gtk_combo_box_text_append_text(
                w,
                s(if spec.1 == "saved-wifi" && val.is_empty() {
                    "Нет сохранённых сетей"
                } else {
                    empty
                })
                .as_ptr(),
            );
            for line in val.lines() {
                let mut fields = line.splitn(3, '\t');
                if let (Some(state), Some(id), Some(label)) =
                    (fields.next(), fields.next(), fields.next())
                {
                    count += 1;
                    gtk_combo_box_text_append(w, s(id).as_ptr(), s(label).as_ptr());
                    if state == "1" {
                        selected = count
                    }
                }
            }
            gtk_combo_box_set_active(w, selected);
            if t.initial {
                g_signal_connect_data(
                    w,
                    s("changed").as_ptr(),
                    device_change,
                    i as Widget,
                    None,
                    0,
                );
            }
            gtk_widget_set_sensitive(w, (count > 0) as i32);
        } else if matches!(spec.1, "volume" | "brightness") {
            gtk_container_foreach(w, remove_child, null_mut());
            {
                if let Ok(level) = val.parse::<f64>() {
                    quick::scale(w, spec.2, spec.1 == "brightness", level.min(100.));
                    gtk_widget_show_all(w)
                } else {
                    label(w, &format!("{}  ·  недоступно", spec.2), "description");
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
            gtk_widget_set_sensitive(w, (!val.is_empty()) as i32);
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
            Some(if on == 0 { "false" } else { "true" }.to_owned()),
            false,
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
        request(w, i, Some(v.to_owned()), false)
    }
}
pub unsafe fn create(page: Widget, n: usize) -> Vec<(usize, Widget)> {
    let mut result = group(page, |p| p.0 == n && !p.1.starts_with("panel-"));
    if n == 8 {
        label(page, "Пункт управления  ·  Win + A", "title");
        label(
            page,
            "Выберите блоки для следующего открытия панели.",
            "description",
        );
        result.extend(group(page, |p| p.1.starts_with("panel-")));
    }
    result
}
pub(super) fn search_terms(n: usize, title: &str) -> String {
    let mut words = title.to_owned();
    for pref in ITEMS.iter().filter(|p| p.0 == n) {
        words.push(' ');
        words.push_str(pref.2);
        if pref.3 != BOOL {
            for (_, choice) in pref.3 {
                words.push(' ');
                words.push_str(choice);
            }
        }
    }
    words.push_str(match n {
        3 => " батарея энергосбережение",
        5 => " экран монитор масштаб подсветка ночной режим",
        8 => " пункт управления панель центр управления док",
        9 => " фокус тишина",
        10 => " динамики наушники аудио",
        11 => " язык раскладка",
        _ => "",
    });
    normalized(&words)
}
pub(super) unsafe fn panel(page: Widget, keys: &[&str]) -> Vec<(usize, Widget)> {
    group(page, |p| keys.contains(&p.1))
}
unsafe fn group(page: Widget, include: impl Fn(&Preference) -> bool) -> Vec<(usize, Widget)> {
    let mut items = Vec::new();
    if !ITEMS.iter().any(&include) {
        return items;
    }
    let group = gtk_box_new(1, 0);
    gtk_widget_set_name(group, s("group").as_ptr());
    add(page, group, false);
    for (i, pref) in ITEMS.iter().enumerate().filter(|(_, v)| include(v)) {
        let line = gtk_box_new(0, 12);
        gtk_widget_set_name(line, s("setting-row").as_ptr());
        add(group, line, false);
        let slider = matches!(pref.1, "volume" | "brightness");
        if !slider {
            label(line, pref.2, "title");
        }
        let w = if devices::device(pref.1) {
            gtk_combo_box_text_new()
        } else if slider {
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
        request(w, i, None, first)
    }
}
#[test]
fn preference_ids() {
    let b = include_str!("../bin/timor-setting");
    for pref in ITEMS {
        assert!(b.contains(pref.1) || devices::device(pref.1));
        assert!(pref.0 < 17);
        assert!(pref
            .3
            .iter()
            .all(|(value, name)| !value.is_empty() && !name.is_empty()))
    }
}
