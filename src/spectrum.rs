//! Single-instance audio visualizer. GTK and Cairo always stay on the main thread.
mod analysis;
mod audio;
mod paint;
use super::*;
use audio::{Engine, Frame, State};
use std::cell::RefCell;
use std::fs;

#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_drawing_area_new() -> Widget;
    fn gtk_widget_queue_draw(w: Widget);
    fn gtk_widget_get_allocated_width(w: Widget) -> i32;
    fn gtk_widget_get_allocated_height(w: Widget) -> i32;
    fn gtk_widget_get_window(w: Widget) -> Widget;
    fn gtk_widget_get_mapped(w: Widget) -> i32;
    fn gtk_button_new_with_label(label: Str) -> Widget;
    fn gtk_button_set_label(b: Widget, v: Str);
    fn gtk_label_set_text(w: Widget, v: Str);
    fn gtk_window_fullscreen(w: Widget);
    fn gtk_window_unfullscreen(w: Widget);
    fn gtk_window_close(w: Widget);
}
#[cfg_attr(target_os = "linux", link(name = "gdk-3"))]
extern "C" {
    fn gdk_event_get_keyval(e: Widget, k: *mut u32) -> i32;
    fn gdk_window_get_state(w: Widget) -> u32;
}
#[cfg_attr(target_os = "linux", link(name = "glib-2.0"))]
extern "C" {
    fn g_timeout_add(ms: u32, callback: unsafe extern "C" fn(Widget) -> i32, data: Widget) -> u32;
    fn g_source_remove(id: u32) -> i32;
}
struct Ui {
    win: Widget,
    area: Widget,
    bar: Widget,
    status: Widget,
    buttons: [Widget; 8],
    frame: Frame,
    engine: Engine,
    timer: u32,
    quiet: bool,
    paused: bool,
    full: bool,
    scene: usize,
    palette: usize,
}
thread_local! {static UI:RefCell<Option<Ui>>=const{RefCell::new(None)};}
fn preferences(text: &str) -> (usize, usize) {
    let mut parts = text.split_ascii_whitespace();
    let mut next = || {
        parts
            .next()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&n| n < 3)
            .unwrap_or(0)
    };
    (next(), next())
}
#[test]
fn bounded_preferences() {
    assert_eq!(preferences("2 1"), (2, 1));
    assert_eq!(preferences("-1 99"), (0, 0));
    assert_eq!(preferences(""), (0, 0))
}
fn caption(state: State) -> &'static str {
    match state {
        State::Idle => "Включите музыку или видео",
        State::Playing => "Звук системы",
        State::Unavailable => "Аудиовыход недоступен",
        State::Paused => "Визуализация на паузе",
    }
}
impl Ui {
    unsafe fn style(&self) {
        for (i, &b) in self.buttons.iter().enumerate() {
            let name = if i == self.scene || i == self.palette + 3 {
                "spectrum-on"
            } else {
                "spectrum-choice"
            };
            gtk_widget_set_name(b, s(name).as_ptr())
        }
        gtk_button_set_label(
            self.buttons[6],
            s(if self.paused {
                "Продолжить"
            } else {
                "Пауза"
            })
            .as_ptr(),
        );
    }
    unsafe fn update(&mut self) {
        let g = gtk_widget_get_window(self.win);
        let visible = !g.is_null()
            && gtk_widget_get_mapped(self.win) != 0
            && gdk_window_get_state(g) & 2 == 0;
        self.engine.enable(visible && !self.paused);
        let next = if self.paused {
            Frame {
                levels: self.frame.levels,
                state: State::Paused,
            }
        } else {
            self.engine.current()
        };
        if next.state != self.frame.state {
            gtk_label_set_text(self.status, s(caption(next.state)).as_ptr());
        }
        if visible && self.frame.levels != next.levels {
            gtk_widget_queue_draw(self.area)
        }
        self.frame = next;
        let period = if !visible || self.frame.state != State::Playing {
            280
        } else if self.quiet {
            85
        } else {
            41
        };
        self.timer = g_timeout_add(period, tick, null_mut())
    }
    unsafe fn action(&mut self, id: usize) {
        match id {
            0..=5 => {
                if id < 3 {
                    self.scene = id
                } else {
                    self.palette = id - 3
                }
                let path = layout::dir();
                let _ = fs::create_dir_all(&path);
                let _ = fs::write(
                    path.join("spectrum"),
                    format!("{} {}\n", self.scene, self.palette),
                );
                gtk_widget_queue_draw(self.area)
            }
            6 => {
                self.paused = !self.paused;
                self.engine.enable(!self.paused);
            }
            7 => {
                self.full = !self.full;
                gtk_widget_set_visible(self.bar, (!self.full) as i32);
                if self.full {
                    gtk_window_fullscreen(self.win)
                } else {
                    gtk_window_unfullscreen(self.win)
                }
            }
            8 => {
                if let Ok(mut child) = Command::new("celluloid").spawn() {
                    std::thread::spawn(move || {
                        let _ = child.wait();
                    });
                }
            }
            _ => return,
        }
        self.style()
    }
}
unsafe extern "C" fn tick(_: Widget) -> i32 {
    UI.with(|ui| {
        if let Some(v) = ui.borrow_mut().as_mut() {
            v.update()
        }
    });
    0
}
unsafe extern "C" fn button(_: Widget, id: Widget) {
    UI.with(|ui| {
        if let Some(v) = ui.borrow_mut().as_mut() {
            v.action(id as usize)
        }
    })
}
unsafe extern "C" fn destroy(_: Widget, _: Widget) {
    let old = UI.with(|ui| ui.borrow_mut().take());
    if let Some(v) = old {
        if v.timer != 0 {
            g_source_remove(v.timer);
        }
        drop(v);
    }
}
unsafe extern "C" fn draw(area: Widget, c: Widget, _: Widget) -> i32 {
    UI.with(|ui| {
        if let Some(v) = ui.borrow().as_ref() {
            let w = gtk_widget_get_allocated_width(area) as f64;
            let h = gtk_widget_get_allocated_height(area) as f64;
            paint::draw(c, w, h, &v.frame.levels, v.scene, v.palette);
        }
    });
    1
}
unsafe extern "C" fn key(win: Widget, e: Widget, _: Widget) -> i32 {
    let mut k = 0;
    gdk_event_get_keyval(e, &mut k);
    let id = match k {
        49..=54 => (k - 49) as usize,
        32 => 6,
        0xffc8 => 7, // F11
        0xff1b => {
            if !UI.with(|ui| ui.borrow().as_ref().is_some_and(|v| v.full)) {
                gtk_window_close(win);
                return 1;
            }
            7
        }
        _ => return 0,
    };
    button(win, id as Widget);
    1
}
unsafe fn choice(parent: Widget, title: &str, i: usize) -> Widget {
    let b = gtk_button_new_with_label(s(title).as_ptr());
    g_signal_connect_data(b, s("clicked").as_ptr(), button, i as Widget, None, 0);
    add(parent, b, false);
    b
}
unsafe extern "C" fn activate(app: Widget, _: Widget) {
    let existing = gtk_application_get_active_window(app);
    if !existing.is_null() {
        gtk_window_present(existing);
        return;
    }
    load_css();
    let win = gtk_application_window_new(app);
    gtk_window_set_title(win, s("Визуализатор").as_ptr());
    gtk_window_set_default_size(
        win,
        852,
        (gdk_screen_get_height(gdk_screen_get_default()) - 185).clamp(340, 558),
    );
    gtk_window_set_position(win, 1);
    gtk_window_set_icon_name(win, s("timor-spectrum").as_ptr());
    let header = settings::header(win, gtk_box_new(0, 0), 124);
    label(header, "Визуализатор", "top-title");
    add(header, gtk_box_new(0, 0), true);
    let status = gtk_label_new(s(caption(State::Idle)).as_ptr());
    gtk_widget_set_name(status, s("tiny").as_ptr());
    add(header, status, false);
    choice(header, "Плеер", 8);
    let panel = gtk_box_new(1, 0);
    gtk_container_add(win, panel);
    let area = gtk_drawing_area_new();
    add(panel, area, true);
    let bar = gtk_box_new(0, 5);
    gtk_widget_set_name(bar, s("spectrum-bar").as_ptr());
    add(panel, bar, false);
    let titles = [
        "Орбита",
        "Спектр",
        "Волна",
        "Лёд",
        "Закат",
        "Луна",
        "Пауза",
        "Во весь экран",
    ];
    let buttons = std::array::from_fn(|i| {
        if i == 3 || i == 6 {
            add(bar, gtk_box_new(0, 0), true)
        }
        let b = choice(bar, titles[i], i);
        let hint = match i {
            6 => "Приостановить визуализацию  ·  Пробел".to_string(),
            7 => "Полный экран  ·  F11    Выход  ·  Esc".to_string(),
            _ => format!("{}  ·  {}", titles[i], i + 1),
        };
        gtk_widget_set_tooltip_text(b, s(&hint).as_ptr());
        b
    });
    type Handler = unsafe extern "C" fn(Widget, Widget, Widget) -> i32;
    for (w, signal, cb) in [
        (area, "draw", draw as Handler),
        (win, "key-press-event", key as Handler),
    ] {
        g_signal_connect_data(
            w,
            s(signal).as_ptr(),
            std::mem::transmute::<Handler, unsafe extern "C" fn(Widget, Widget)>(cb),
            null_mut(),
            None,
            0,
        );
    }
    g_signal_connect_data(win, s("destroy").as_ptr(), destroy, null_mut(), None, 0);
    let (scene, palette) =
        preferences(&fs::read_to_string(layout::dir().join("spectrum")).unwrap_or_default());
    let quiet =
        fs::read_to_string(layout::dir().join("effects")).is_ok_and(|s| s.trim() == "quiet");
    let ui = Ui {
        win,
        area,
        bar,
        status,
        buttons,
        frame: Frame::empty(State::Idle),
        engine: Engine::new(quiet),
        timer: 0,
        quiet,
        paused: false,
        full: false,
        scene,
        palette,
    };
    ui.style();
    UI.with(|cell| *cell.borrow_mut() = Some(ui));
    gtk_widget_show_all(win);
    tick(null_mut());
}
pub unsafe fn run() {
    let app = gtk_application_new(s("org.timor.Spectrum").as_ptr(), 0);
    g_signal_connect_data(app, s("activate").as_ptr(), activate, null_mut(), None, 0);
    let status = g_application_run(app, 0, null_mut());
    g_object_unref(app);
    if status != 0 {
        std::process::exit(status)
    }
}
