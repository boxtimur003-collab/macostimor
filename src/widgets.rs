//! GTK desktop surfaces and settings gallery. No web view or network service.
mod island;
use super::*;
use crate::{
    card::{card, Reading},
    layout::*,
};
use std::{
    cell::RefCell,
    fs,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_init_check(a: Widget, b: Widget) -> i32;
    fn gtk_window_new(t: i32) -> Widget;
    fn gtk_window_set_resizable(w: Widget, v: i32);
    fn gtk_window_set_decorated(w: Widget, v: i32);
    fn gtk_window_set_skip_taskbar_hint(w: Widget, v: i32);
    fn gtk_window_set_skip_pager_hint(w: Widget, v: i32);
    fn gtk_window_set_accept_focus(w: Widget, v: i32);
    fn gtk_window_set_keep_below(w: Widget, v: i32);
    fn gtk_window_stick(w: Widget);
    fn gtk_window_move(w: Widget, x: i32, y: i32);
    fn gtk_window_get_position(w: Widget, x: *mut i32, y: *mut i32);
    fn gtk_widget_set_visual(w: Widget, v: Widget);
    fn gtk_widget_add_events(w: Widget, m: i32);
    fn gtk_widget_destroy(w: Widget);
    fn gtk_image_new() -> Widget;
    fn gtk_image_set_from_pixbuf(w: Widget, p: Widget);
    fn gtk_button_new_with_label(t: Str) -> Widget;
    fn gtk_button_set_label(b: Widget, t: Str);
    fn gtk_main();
    fn gtk_main_quit();
}
#[cfg_attr(target_os = "linux", link(name = "gdk-3"))]
extern "C" {
    fn gdk_screen_get_rgba_visual(s: Widget) -> Widget;
    fn gdk_screen_get_primary_monitor(s: Widget) -> i32;
    fn gdk_screen_get_monitor_geometry(s: Widget, n: i32, r: *mut i32);
    fn gdk_event_get_button(e: Widget, b: *mut u32) -> i32;
    fn gdk_event_get_root_coords(e: Widget, x: *mut f64, y: *mut f64) -> i32;
}
#[cfg_attr(target_os = "linux", link(name = "gdk_pixbuf-2.0"))]
extern "C" {
    fn gdk_pixbuf_loader_new_with_type(t: Str, e: Widget) -> Widget;
    fn gdk_pixbuf_loader_write(l: Widget, b: *const u8, n: usize, e: Widget) -> i32;
    fn gdk_pixbuf_loader_close(l: Widget, e: Widget) -> i32;
    fn gdk_pixbuf_loader_get_pixbuf(l: Widget) -> Widget;
}
#[cfg_attr(target_os = "linux", link(name = "glib-2.0"))]
extern "C" {
    fn g_date_time_new_now_local() -> Widget;
    fn g_date_time_get_year(t: Widget) -> i32;
    fn g_date_time_get_hour(t: Widget) -> i32;
    fn g_date_time_get_minute(t: Widget) -> i32;
    fn g_date_time_get_day_of_month(t: Widget) -> i32;
    fn g_date_time_get_day_of_week(t: Widget) -> i32;
    fn g_date_time_get_month(t: Widget) -> i32;
    fn g_date_time_unref(t: Widget);
    fn g_timeout_add(ms: u32, cb: unsafe extern "C" fn(Widget) -> i32, data: Widget) -> u32;
}
unsafe fn image(w: Widget, svg: &str) {
    let loader = gdk_pixbuf_loader_new_with_type(s("svg").as_ptr(), null_mut());
    if loader.is_null() {
        return;
    }
    let wrote = gdk_pixbuf_loader_write(loader, svg.as_ptr(), svg.len(), null_mut());
    if gdk_pixbuf_loader_close(loader, null_mut()) != 0 && wrote != 0 {
        let pix = gdk_pixbuf_loader_get_pixbuf(loader);
        if !pix.is_null() {
            gtk_image_set_from_pixbuf(w, pix)
        }
    }
    g_object_unref(loader)
}
unsafe fn screen() -> [i32; 4] {
    let mut r = [0; 4];
    let d = gdk_screen_get_default();
    gdk_screen_get_monitor_geometry(d, gdk_screen_get_primary_monitor(d).max(0), r.as_mut_ptr());
    [r[0], r[1] + 50, r[2].max(300), (r[3] - 130).max(240)]
}
fn dark(l: Layout) -> bool {
    match l.mode {
        1 => false,
        2 => true,
        _ => {
            fs::read_to_string(dir().join("active"))
                .unwrap_or_default()
                .trim()
                == "dark"
        }
    }
}
fn launch(bin: &'static str, args: &[&str]) {
    let mut cmd = Command::new(bin);
    cmd.args(args);
    std::thread::spawn(move || {
        let _ = cmd.status();
    });
}
fn save(v: &Layout) {
    if v.store().is_err() {
        launch(
            "notify-send",
            &["Виджеты", "Не удалось сохранить расположение"],
        )
    }
}
struct Gallery {
    buttons: Vec<Widget>,
    pics: Vec<Widget>,
    size: Vec<Widget>,
    mode: Vec<Widget>,
    toggle: Widget,
    island: Widget,
}
// Rust 1.85 (Debian 13) has no Default implementation for raw GTK pointers.
impl Default for Gallery {
    fn default() -> Self {
        Self {
            buttons: Vec::new(),
            pics: Vec::new(),
            size: Vec::new(),
            mode: Vec::new(),
            toggle: null_mut(),
            island: null_mut(),
        }
    }
}
thread_local! {static GALLERY:RefCell<Gallery>=RefCell::new(Gallery::default());}
unsafe fn select(b: Widget, active: bool) {
    gtk_widget_set_name(b, s(if active { "pill-on" } else { "pill" }).as_ptr())
}
pub unsafe fn reload() {
    refresh(Layout::load())
}
unsafe fn refresh(v: Layout) {
    let d = dark(v);
    GALLERY.with(|g| {
        let g = g.borrow();
        if !g.island.is_null() {
            select(g.island, v.island);
        }
        for (i, &b) in g.buttons.iter().enumerate() {
            let added = v.pos[i].is_some();
            gtk_button_set_label(
                b,
                s(if added {
                    "Убрать"
                } else {
                    "+ Добавить"
                })
                .as_ptr(),
            );
            select(b, !added);
            image(
                g.pics[i],
                &card(
                    i,
                    [78, 90, 104][v.size],
                    d,
                    v.mode == 3,
                    &Reading::default(),
                ),
            );
        }
        for (n, &b) in g.size.iter().enumerate() {
            select(b, n == v.size)
        }
        for (n, &b) in g.mode.iter().enumerate() {
            select(b, n == v.mode)
        }
        gtk_button_set_label(
            g.toggle,
            s(if v.visible {
                "Скрыть все"
            } else {
                "Показать все"
            })
            .as_ptr(),
        );
    });
}
unsafe extern "C" fn choose(_: Widget, data: Widget) {
    let mut v = Layout::load();
    let id = data as usize;
    let [_, _, w, h] = screen();
    match id {
        0..=6 => {
            if v.pos[id].is_some() {
                v.pos[id] = None
            } else {
                v.pos[id] = Some((9999, 9999));
                v.visible = true
            }
        }
        10..=12 => v.size = id - 10,
        20..=23 => v.mode = id - 20,
        33 => v.island = !v.island,
        40..=42 => {
            let (style, size, wall, items): (usize, usize, &str, &[usize]) = match id {
                40 => (3, 1, "night", &[0, 1, 2, 3, 6]),
                41 => (1, 0, "silk", &[1, 3, 6]),
                _ => (2, 1, "prism", &[2, 3, 5]),
            };
            v.mode = style;
            v.size = size;
            v.island = true;
            v.visible = true;
            v.pos = [None; NUM];
            for &i in items {
                v.pos[i] = Some((9999, 9999));
            }
            launch("timor-look", &[wall]);
        }
        30 => {
            v.visible = true;
            for j in FIRST {
                v.pos[j] = Some((0, 0))
            }
        }
        31 => v.visible = !v.visible,
        _ => {}
    }
    v.arrange(w, h, id == 30 || id == 32);
    save(&v);
    refresh(v);
    if v.active() {
        launch("systemctl", &["--user", "start", "timor-widgets.service"])
    }
}
unsafe fn btn(row: Widget, name: &str, index: usize) -> Widget {
    let b = gtk_button_new_with_label(s(name).as_ptr());
    select(b, false);
    add(row, b, false);
    g_signal_connect_data(b, s("clicked").as_ptr(), choose, index as Widget, None, 0);
    b
}
pub unsafe fn gallery(page: Widget) {
    let mut g = Gallery::default();
    let actions = gtk_box_new(0, 6);
    add(page, actions, false);
    btn(actions, "Основные", 30);
    g.island = btn(actions, "Островок", 33);
    btn(actions, "Выровнять", 32);
    add(actions, gtk_box_new(0, 0), true);
    g.toggle = btn(actions, "Скрыть все", 31);
    let panel = gtk_box_new(1, 8);
    gtk_widget_set_name(panel, s("group").as_ptr());
    gtk_container_set_border_width(panel, 10);
    add(page, panel, false);
    let presets = gtk_box_new(0, 4);
    add(panel, presets, false);
    label(presets, "Обои и виджеты", "title");
    add(presets, gtk_box_new(0, 0), true);
    for (i, n) in ["Сияние", "Фокус", "Музыка"].iter().enumerate() {
        let b = btn(presets, n, 40 + i);
        gtk_widget_set_tooltip_text(
            b,
            s("Заменить обои и расположение виджетов. Dock сохранится.").as_ptr(),
        );
    }
    for (id, name, values) in [
        (10, "Размер", &["Малый", "Средний", "Большой"][..]),
        (20, "Стиль", &["Авто", "Светлый", "Тёмный", "Стекло"][..]),
    ] {
        let r = gtk_box_new(0, 4);
        add(panel, r, false);
        label(r, name, "title");
        add(r, gtk_box_new(0, 0), true);
        for (i, t) in values.iter().enumerate() {
            let b = btn(r, t, id + i);
            if id == 10 {
                g.size.push(b)
            } else {
                g.mode.push(b)
            }
        }
    }
    label(
        page,
        "Перетаскивайте карточки на столе. Правая кнопка открывает галерею.",
        "description",
    );
    // Two half-width cards per row, with a full-width player.
    let mut row = null_mut();
    for i in [0, 1, 2, 3, 4, 5, 6] {
        if [0, 2, 3, 5].contains(&i) {
            row = gtk_box_new(0, 9);
            gtk_box_set_homogeneous(row, 1);
            add(page, row, false)
        }
        let r = gtk_box_new(0, 10);
        gtk_widget_set_name(r, s("group").as_ptr());
        gtk_container_set_border_width(r, 9);
        add(row, r, true);
        let pic = gtk_image_new();
        add(r, pic, false);
        g.pics.push(pic);
        let text = gtk_box_new(1, 7);
        add(r, text, true);
        label(text, NAMES[i], "title");
        if i == 2 {
            label(text, "Системный плеер", "tiny")
        }
        g.buttons.push(btn(text, "+ Добавить", i));
    }
    GALLERY.with(|cell| *cell.borrow_mut() = g);
}

struct Runtime {
    island: island::Island,
    layout: Layout,
    reading: Reading,
    windows: [Widget; NUM],
    images: [Widget; NUM],
    last: [String; NUM],
    focus: Focus,
    last_cpu: Option<(u64, u64)>,
    sample: u64,
    media_due: u64,
    battery_due: u64,
    quiet: bool,
    screen: [i32; 4],
    dark: bool,
    drag: Option<(usize, i32, i32, i32, i32)>,
}
impl Default for Runtime {
    fn default() -> Self {
        Self {
            island: island::Island::default(),
            layout: Layout::default(),
            reading: Reading::default(),
            windows: [null_mut(); NUM],
            images: [null_mut(); NUM],
            last: std::array::from_fn(|_| String::new()),
            focus: Focus::default(),
            last_cpu: None,
            sample: 0,
            media_due: 0,
            battery_due: 0,
            quiet: false,
            screen: [0; 4],
            dark: false,
            drag: None,
        }
    }
}
#[test]
fn no_gtk_handles_before_initialization() {
    let gallery = Gallery::default();
    let runtime = Runtime::default();
    assert!(gallery.toggle.is_null());
    assert!(runtime
        .windows
        .iter()
        .chain(runtime.images.iter())
        .all(|p| p.is_null()));
    assert!(runtime.last.iter().all(String::is_empty));
    assert!(runtime.drag.is_none());
}
thread_local! {static APP:RefCell<Runtime>=RefCell::new(Runtime::default());}
struct Track {
    title: String,
    artist: String,
    playing: bool,
    elapsed: u64,
    duration: u64,
}
fn parse_track(input: &str) -> Track {
    let mut lines = input.lines();
    let playing = lines.next() == Some("Playing");
    let seconds =
        |n: Option<&str>| n.and_then(|s| s.parse::<u64>().ok()).unwrap_or_default() / 1_000_000;
    let duration = seconds(lines.next());
    let elapsed = seconds(lines.next()).min(duration);
    let artist = lines
        .next()
        .filter(|v| !v.is_empty())
        .unwrap_or("Системный плеер")
        .to_string();
    let title = lines.next().unwrap_or_default().to_string();
    Track {
        title,
        artist,
        playing,
        elapsed,
        duration,
    }
}
fn seek(x: f64, width: f64, duration: u64) -> u64 {
    (((x - 24.) / (width - 48.)).clamp(0., 1.) * duration as f64).round() as u64
}
#[test]
fn media_metadata() {
    let t = parse_track("Playing\n200000000\n77000000\nГруппа\nПесня");
    assert!(t.playing);
    assert_eq!((t.elapsed, t.duration), (77, 200));
    assert_eq!(parse_track("Paused\n0\n900\n\nРадио").duration, 0);
    assert_eq!(parse_track("").title, "");
    assert_eq!(seek(208., 416., 200), 100);
    assert_eq!(seek(600., 416., 200), 200);
}
static PLAYER: Mutex<Option<Track>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
fn music() {
    if BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        let text = Command::new("timeout")
            .args([
                "2",
                "playerctl",
                "metadata",
                "--format",
                "{{status}}\n{{mpris:length}}\n{{position}}\n{{artist}}\n{{title}}",
            ])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        if let Ok(mut p) = PLAYER.lock() {
            *p = Some(parse_track(&text));
        }
        BUSY.store(false, Ordering::Relaxed)
    });
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn battery() -> Option<u32> {
    fs::read_dir("/sys/class/power_supply")
        .ok()?
        .flatten()
        .find_map(|e| {
            if fs::read_to_string(e.path().join("type")).ok()?.trim() != "Battery" {
                return None;
            }
            fs::read_to_string(e.path().join("capacity"))
                .ok()?
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|v| *v <= 100)
        })
}
unsafe fn update_clock(m: &mut Reading) {
    let t = g_date_time_new_now_local();
    if t.is_null() {
        return;
    }
    m.year = g_date_time_get_year(t) as u32;
    m.hour = g_date_time_get_hour(t) as u32;
    m.minute = g_date_time_get_minute(t) as u32;
    m.day = g_date_time_get_day_of_month(t) as u32;
    m.month = (g_date_time_get_month(t) - 1) as usize;
    m.weekday = (g_date_time_get_day_of_week(t) - 1) as usize;
    g_date_time_unref(t)
}
unsafe fn paint(a: &mut Runtime, i: usize) {
    if a.images[i].is_null() {
        return;
    }
    let side = a.layout.side(a.screen[2], a.screen[3]);
    let svg = card(i, side, a.dark, a.layout.mode == 3, &a.reading);
    if a.last[i] != svg {
        image(a.images[i], &svg);
        a.last[i] = svg
    }
}
unsafe fn redraw_focus(a: &mut Runtime) {
    a.reading.left = a.focus.left;
    a.reading.running = a.focus.deadline.is_some();
    paint(a, 1)
}
unsafe fn click(a: &mut Runtime, i: usize, x: f64, y: f64) {
    let side = a.layout.side(a.screen[2], a.screen[3]) as f64;
    let x = 200. * x / side;
    let y = 200. * y / side;
    match i {
        1 => {
            if y >= 157. {
                let minutes = [5, 15, 25, 50][(((x - 12.) / 44.) as usize).min(3)];
                a.reading.minutes = minutes;
                a.focus.set(minutes)
            } else {
                if a.focus.left == 0 {
                    a.focus.set(a.reading.minutes)
                }
                a.focus.toggle(now())
            }
            redraw_focus(a)
        }
        2 => {
            let d = x - (200. * (2. + 12. / side) + 125.) / 2.;
            let width = 200. * (2. + 12. / side);
            if (142.0..=170.).contains(&y) && a.reading.duration > 0 {
                let target = seek(x, width, a.reading.duration);
                launch("playerctl", &["position", &target.to_string()]);
                a.reading.elapsed = target;
                paint(a, 2);
            } else if y >= 81. && y <= 136. && d.abs() <= 78. && !a.reading.track.is_empty() {
                launch(
                    "playerctl",
                    &[if d < -26. {
                        "previous"
                    } else if d > 26. {
                        "next"
                    } else {
                        "play-pause"
                    }],
                )
            } else {
                launch("celluloid", &[])
            }
            a.media_due = 0;
        }
        0 | 5 => launch("xfce4-taskmanager", &[]),
        3 | 6 => launch("orage", &[]),
        4 => launch("timor-control", &[]),
        _ => {}
    }
}
unsafe fn coords(e: Widget) -> (i32, i32) {
    let (mut x, mut y) = (0., 0.);
    gdk_event_get_root_coords(e, &mut x, &mut y);
    (x.round() as i32, y.round() as i32)
}
unsafe extern "C" fn press(win: Widget, e: Widget, data: Widget) -> i32 {
    let mut b = 0;
    gdk_event_get_button(e, &mut b);
    if b == 3 {
        launch("timor-widgets", &[]);
        return 1;
    }
    if b == 1 {
        let (x, y) = coords(e);
        let (mut u, mut v) = (0, 0);
        gtk_window_get_position(win, &mut u, &mut v);
        APP.with(|cell| cell.borrow_mut().drag = Some((data as usize, x, y, u, v)))
    }
    1
}
unsafe extern "C" fn motion(win: Widget, e: Widget, _: Widget) -> i32 {
    APP.with(|cell| {
        let a = cell.borrow();
        if let Some((i, x, y, u, v)) = a.drag {
            let (p, q) = coords(e);
            let [l, t, w, h] = a.screen;
            let (width, s, _, _) = a.layout.bounds(i, w, h);
            if (p - x).abs() + (q - y).abs() > 4 {
                gtk_window_move(
                    win,
                    (u + p - x).clamp(l, l + (w - width).max(0)),
                    (v + q - y).clamp(t, t + (h - s).max(0)),
                )
            }
        }
    });
    1
}
unsafe extern "C" fn release(win: Widget, e: Widget, _: Widget) -> i32 {
    APP.with(|cell| {
        let mut a = cell.borrow_mut();
        if let Some((i, x, y, u, v)) = a.drag.take() {
            let (p, q) = coords(e);
            if (p - x).abs() + (q - y).abs() <= 4 {
                gtk_window_move(win, u, v);
                click(&mut a, i, (x - u) as f64, (y - v) as f64);
                return;
            }
            let [l, t, w, h] = a.screen;
            let mut next = Layout::load();
            if next.pos[i].is_none() {
                return;
            }
            next.place(i, u + p - x - l, v + q - y - t, w, h);
            next.arrange(w, h, false);
            save(&next);
            if let Some((x, y, _, _)) = next.absolute(i, w, h) {
                gtk_window_move(win, l + x, t + y)
            }
        }
    });
    1
}
unsafe fn window(i: usize) -> (Widget, Widget) {
    let win = gtk_window_new(0);
    let vis = gdk_screen_get_rgba_visual(gdk_screen_get_default());
    if !vis.is_null() {
        gtk_widget_set_visual(win, vis)
    }
    gtk_widget_set_name(win, s("desktop-widget").as_ptr());
    let title = if i == NUM {
        "Медиаостровок".to_string()
    } else {
        format!("Виджет · {}", NAMES[i])
    };
    gtk_window_set_title(win, s(&title).as_ptr());
    gtk_window_set_decorated(win, 0);
    gtk_window_set_resizable(win, 0);
    gtk_window_set_skip_taskbar_hint(win, 1);
    gtk_window_set_skip_pager_hint(win, 1);
    gtk_window_set_accept_focus(win, 0);
    gtk_window_set_keep_below(win, 1);
    gtk_window_stick(win);
    let image = gtk_image_new();
    gtk_container_add(win, image);
    gtk_widget_add_events(win, (1 << 8) | (1 << 9) | (1 << 5));
    type Event = unsafe extern "C" fn(Widget, Widget, Widget) -> i32;
    if i == NUM {
        g_signal_connect_data(
            win,
            s("button-press-event").as_ptr(),
            std::mem::transmute::<Event, unsafe extern "C" fn(Widget, Widget)>(
                island::click as Event,
            ),
            null_mut(),
            None,
            0,
        );
        return (win, image);
    }
    for (name, cb) in [
        ("button-press-event", press as Event),
        ("motion-notify-event", motion as Event),
        ("button-release-event", release as Event),
    ] {
        g_signal_connect_data(
            win,
            s(name).as_ptr(),
            std::mem::transmute::<Event, unsafe extern "C" fn(Widget, Widget)>(cb),
            i as Widget,
            None,
            0,
        );
    }
    (win, image)
}
// Keep interactive timers at 1 Hz, and poll slow sources independently.
fn media_interval(quiet: bool, playing: bool) -> u64 {
    match (quiet, playing) {
        (false, true) => 5,
        (true, true) => 10,
        (false, false) => 12,
        (true, false) => 25,
    }
}
#[test]
fn idle_player_backs_off() {
    assert!(media_interval(false, false) > media_interval(false, true));
    assert!(media_interval(true, false) > media_interval(false, false));
    assert!(media_interval(true, true) < media_interval(true, false));
}
unsafe extern "C" fn tick(_: Widget) -> i32 {
    APP.with(|cell| {
        let mut a = cell.borrow_mut();
        let mut next = Layout::load();
        let rect = screen();
        let [l, t, w, h] = rect;
        if !next.active() {
            gtk_main_quit();
            return 0;
        }
        let ts = now();
        let changed = next != a.layout || rect != a.screen;
        if changed && a.drag.is_none() {
            next.arrange(w, h, false);
            if next != Layout::load() {
                save(&next)
            }
            a.layout = next;
            a.screen = rect;
            a.sample = 0;
            a.media_due = 0;
            a.battery_due = 0;
            for i in 0..NUM {
                if next.pos[i].is_none() && !a.windows[i].is_null() {
                    gtk_widget_destroy(a.windows[i]);
                    a.windows[i] = null_mut();
                    a.images[i] = null_mut();
                    a.last[i].clear();
                    if i == 1 {
                        a.focus.set(25);
                        a.reading.minutes = 25
                    }
                }
            }
        }
        let last_clock = (a.reading.hour, a.reading.minute, a.reading.day);
        let last_theme = a.dark;
        let sampled = ts >= a.sample || a.sample.saturating_sub(ts) > 15;
        let old_load = (a.reading.ram, a.reading.power, a.reading.cpu);
        let mut track_changed = false;
        if a.focus.tick(ts) {
            launch("notify-send", &["Фокус", "Время вышло. Сделайте перерыв."])
        }
        if sampled {
            a.quiet = fs::read_to_string(dir().join("effects")).is_ok_and(|s| s.trim() == "quiet");
            a.dark = dark(a.layout);
            if a.layout.pos[0].is_some() {
                a.reading.ram = fs::read_to_string("/proc/meminfo")
                    .ok()
                    .and_then(|v| memory(&v))
            }
            if a.layout.pos[5].is_some() {
                let current = fs::read_to_string("/proc/stat")
                    .ok()
                    .and_then(|v| cpu(v.lines().next()?));
                a.reading.cpu = current.zip(a.last_cpu).and_then(|((n, idle), (p, old))| {
                    let span = n.checked_sub(p)?;
                    Some(
                        (span.saturating_sub(idle.saturating_sub(old)) * 100).checked_div(span)?
                            as u32,
                    )
                });
                a.last_cpu = current;
            }
            a.sample = ts + if a.quiet { 15 } else { 5 };
        }
        if a.layout.pos[4].is_some()
            && (ts >= a.battery_due || a.battery_due.saturating_sub(ts) > 60)
        {
            a.reading.power = battery();
            a.battery_due = ts + if a.quiet { 60 } else { 30 };
        }
        if (a.layout.island || a.layout.pos[2].is_some())
            && (ts >= a.media_due || a.media_due.saturating_sub(ts) > 25)
        {
            music();
            a.media_due = ts + media_interval(a.quiet, a.reading.playing);
        }
        let latest = PLAYER.lock().ok().and_then(|mut data| data.take());
        if let Some(track) = latest {
            if track.playing != a.reading.playing {
                a.media_due = ts + media_interval(a.quiet, track.playing);
            }
            let old = &a.reading;
            track_changed = old.track != track.title
                || old.artist != track.artist
                || old.playing != track.playing
                || old.elapsed != track.elapsed
                || old.duration != track.duration;
            a.reading.track = track.title;
            a.reading.artist = track.artist;
            a.reading.playing = track.playing;
            a.reading.duration = track.duration;
            a.reading.elapsed = track.elapsed;
        } else if a.reading.playing && a.reading.elapsed < a.reading.duration {
            a.reading.elapsed += 1;
            track_changed = true;
        }
        if (changed || sampled || ts % 60 == 0)
            && (a.layout.island || a.layout.pos[3].is_some() || a.layout.pos[6].is_some())
        {
            update_clock(&mut a.reading);
        }
        let clock_changed = last_clock != (a.reading.hour, a.reading.minute, a.reading.day);
        let timer_changed = a.reading.left != a.focus.left;
        a.reading.left = a.focus.left;
        let running_changed = a.reading.running != a.focus.deadline.is_some();
        a.reading.running = a.focus.deadline.is_some();
        island::sync(
            &mut a,
            changed || clock_changed || track_changed || timer_changed || running_changed,
        );
        for i in 0..NUM {
            if let Some((x, y, _, _)) = a.layout.absolute(i, w, h) {
                let fresh = a.windows[i].is_null();
                if fresh {
                    let (win, img) = window(i);
                    a.windows[i] = win;
                    a.images[i] = img;
                }
                let dirty = match i {
                    1 => timer_changed,
                    2 => track_changed,
                    3 | 6 => clock_changed,
                    0 => old_load.0 != a.reading.ram,
                    4 => old_load.1 != a.reading.power,
                    5 => old_load.2 != a.reading.cpu,
                    _ => false,
                };
                if fresh || changed || last_theme != a.dark || dirty {
                    paint(&mut a, i);
                }
                if (changed || fresh) && a.drag.is_none() {
                    gtk_window_move(a.windows[i], l + x, t + y)
                }
                if fresh {
                    gtk_widget_show_all(a.windows[i])
                }
            }
        }
        1
    })
}
pub unsafe fn run() {
    if !Layout::load().active() || gtk_init_check(null_mut(), null_mut()) == 0 {
        return;
    }
    load_css();
    APP.with(|c| {
        let mut a = c.borrow_mut();
        a.focus.set(25);
        a.reading.track.clear();
        a.reading.elapsed = 0;
        a.reading.duration = 0;
        a.reading.artist = "Системный плеер".into();
        a.reading.power = None;
        a.reading.cpu = None
    });
    if tick(null_mut()) != 0 {
        g_timeout_add(1000, tick, null_mut());
        gtk_main()
    }
}
