//! File dialogs share the GTK theme. A scoped worker keeps the copy dialog responsive.
use super::*;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_dialog_new() -> Widget;
    fn gtk_window_set_transient_for(w: Widget, parent: Widget);
    fn gtk_window_set_modal(w: Widget, v: i32);
    fn gtk_dialog_get_content_area(d: Widget) -> Widget;
    fn gtk_dialog_add_button(d: Widget, name: Str, response: i32) -> Widget;
    fn gtk_dialog_set_default_response(d: Widget, response: i32);
    fn gtk_dialog_run(d: Widget) -> i32;
    fn gtk_dialog_response(d: Widget, response: i32);
    fn gtk_widget_destroy(w: Widget);
    fn gtk_entry_new() -> Widget;
    fn gtk_entry_set_activates_default(w: Widget, on: i32);
    fn gtk_entry_set_max_length(w: Widget, l: i32);
    fn gtk_editable_select_region(e: Widget, a: i32, b: i32);
    fn gtk_label_set_text(w: Widget, t: Str);
    fn gtk_label_set_line_wrap(w: Widget, val: i32);
    fn gtk_label_set_max_width_chars(w: Widget, val: i32);
    fn gtk_progress_bar_new() -> Widget;
    fn gtk_progress_bar_set_fraction(w: Widget, f: f64);
    fn gtk_text_view_new() -> Widget;
    fn gtk_text_view_set_editable(w: Widget, on: i32);
    fn gtk_text_view_set_cursor_visible(w: Widget, on: i32);
    fn gtk_text_view_get_buffer(w: Widget) -> Widget;
    fn gtk_text_buffer_set_text(w: Widget, t: Str, n: i32);
    fn gtk_text_view_set_wrap_mode(w: Widget, mode: i32);
    fn gtk_image_new_from_pixbuf(p: Widget) -> Widget;
}
#[cfg_attr(target_os = "linux", link(name = "glib-2.0"))]
extern "C" {
    fn g_timeout_add(ms: u32, cb: unsafe extern "C" fn(Widget) -> i32, data: Widget) -> u32;
    fn g_source_remove(id: u32) -> i32;
}
#[cfg_attr(target_os = "linux", link(name = "gdk_pixbuf-2.0"))]
extern "C" {
    fn gdk_pixbuf_new_from_file_at_scale(
        path: Str,
        w: i32,
        h: i32,
        keep: i32,
        error: Widget,
    ) -> Widget;
}
unsafe fn dialog(win: Widget, title: &str) -> (Widget, Widget) {
    let d = gtk_dialog_new();
    gtk_window_set_transient_for(d, win);
    gtk_window_set_modal(d, 1);
    gtk_window_set_position(d, 4);
    gtk_window_set_title(d, s(title).as_ptr());
    gtk_widget_set_name(d, s("file-sheet").as_ptr());
    let area = gtk_dialog_get_content_area(d);
    let body = gtk_box_new(1, 12);
    gtk_container_set_border_width(body, 18);
    gtk_widget_set_size_request(body, 350, -1);
    add(area, body, true);
    (d, body)
}
unsafe fn message(parent: Widget, text: &str) -> Widget {
    let l = gtk_label_new(s(text).as_ptr());
    gtk_label_set_xalign(l, 0.0);
    gtk_label_set_line_wrap(l, 1);
    gtk_label_set_max_width_chars(l, 56);
    add(parent, l, false);
    l
}
pub(super) unsafe fn error(win: Widget, text: &str) {
    let (d, body) = dialog(win, "Файлы");
    message(body, text);
    gtk_dialog_add_button(d, s("Закрыть").as_ptr(), -5);
    gtk_dialog_set_default_response(d, -5);
    gtk_widget_show_all(d);
    gtk_dialog_run(d);
    gtk_widget_destroy(d)
}
pub(super) unsafe fn tag(win: Widget, path: &Path) -> Option<usize> {
    let (d, body) = dialog(win, "Цветная метка");
    message(body, &path.file_name()?.to_string_lossy());
    let current = labels().get(path).copied().unwrap_or(0);
    for (i, (name, _)) in TAGS.iter().enumerate() {
        let b = gtk_dialog_add_button(
            d,
            s(&format!(
                "{}{}",
                if i == current { "✓  " } else { "" },
                name
            ))
            .as_ptr(),
            10 + i as i32,
        );
        gtk_widget_set_name(b, s(&format!("tag{i}")).as_ptr())
    }
    gtk_widget_show_all(d);
    let id = gtk_dialog_run(d) - 10;
    gtk_widget_destroy(d);
    (id >= 0 && (id as usize) < TAGS.len()).then_some(id as usize)
}
pub(super) unsafe fn ask(
    win: Widget,
    title: &str,
    initial: &str,
    parent: &Path,
    accept: &str,
) -> Option<PathBuf> {
    let (d, body) = dialog(win, title);
    label(body, title, "top-title");
    let entry = gtk_entry_new();
    gtk_entry_set_text(entry, s(initial).as_ptr());
    gtk_entry_set_max_length(entry, 255);
    gtk_entry_set_activates_default(entry, 1);
    add(body, entry, false);
    let hint = message(body, &format!("В папке  {}", parent.display()));
    gtk_widget_set_name(hint, s("description").as_ptr());
    gtk_dialog_add_button(d, s("Отмена").as_ptr(), -6);
    let ok = gtk_dialog_add_button(d, s(accept).as_ptr(), -5);
    gtk_widget_set_name(ok, s("pill-on").as_ptr());
    gtk_dialog_set_default_response(d, -5);
    gtk_widget_show_all(d);
    gtk_widget_grab_focus(entry);
    let end = initial
        .rsplit_once('.')
        .filter(|(v, _)| !v.is_empty())
        .map_or(-1, |(v, _)| v.chars().count() as i32);
    gtk_editable_select_region(entry, 0, end);
    let result = loop {
        if gtk_dialog_run(d) != -5 {
            break None;
        }
        let text = CStr::from_ptr(gtk_entry_get_text(entry)).to_string_lossy();
        let next = file_ops::child(parent, &text).and_then(|p| match fs::symlink_metadata(&p) {
            Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(p),
            Err(e) => Err(e),
        });
        match next {
            Ok(p) => break Some(p),
            Err(e) => gtk_label_set_text(hint, s(file_ops::explain(&e)).as_ptr()),
        }
    };
    gtk_widget_destroy(d);
    result
}
pub(super) unsafe fn sort_order(win: Widget, current: Order) -> Option<Order> {
    let (d, body) = dialog(win, "Сортировка");
    message(
        body,
        "Папки всегда идут первыми. Порядок действует в этой вкладке.",
    );
    let options = [Order::Name, Order::Recent, Order::Size, Order::Kind];
    for (i, item) in options.iter().enumerate() {
        let b = gtk_dialog_add_button(d, s(item.title()).as_ptr(), i as i32);
        if *item == current {
            gtk_widget_set_name(b, s("pill-on").as_ptr());
        }
    }
    gtk_widget_show_all(d);
    let id = gtk_dialog_run(d);
    gtk_widget_destroy(d);
    options.get(id as usize).copied()
}
struct Progress {
    dialog: Widget,
    bar: Widget,
    total: u64,
    done: AtomicU64,
    finished: AtomicBool,
}
unsafe extern "C" fn update(p: Widget) -> i32 {
    let c = &*p.cast::<Progress>();
    gtk_progress_bar_set_fraction(
        c.bar,
        (c.done.load(Ordering::Relaxed) as f64 / c.total.max(1) as f64).min(1.),
    );
    if c.finished.load(Ordering::Acquire) {
        gtk_dialog_response(c.dialog, -5)
    }
    1
}
pub(super) unsafe fn copy(win: Widget, src: &Path, dest: &Path) -> io::Result<()> {
    let (d, body) = dialog(win, "Копирование");
    let total = fs::metadata(src).map(|m| m.len()).unwrap_or_default();
    message(
        body,
        &format!(
            "{}   ·   {}",
            dest.file_name().unwrap_or_default().to_string_lossy(),
            bytes(total)
        ),
    );
    let bar = gtk_progress_bar_new();
    add(body, bar, false);
    gtk_dialog_add_button(d, s("Отмена").as_ptr(), -6);
    gtk_widget_show_all(d);
    let p = Progress {
        dialog: d,
        bar,
        total,
        done: AtomicU64::new(0),
        finished: AtomicBool::new(false),
    };
    let cancel = AtomicBool::new(false);
    let result = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let result = file_ops::copy(src, dest, &cancel, &p.done);
            p.finished.store(true, Ordering::Release);
            result
        });
        let id = g_timeout_add(75, update, (&p as *const Progress).cast_mut().cast());
        if gtk_dialog_run(d) != -5 {
            cancel.store(true, Ordering::Relaxed)
        }
        g_source_remove(id);
        worker
            .join()
            .unwrap_or_else(|_| Err(io::ErrorKind::Other.into()))
    });
    gtk_widget_destroy(d);
    result
}
pub(super) unsafe fn preview(win: Widget, path: &Path) {
    use std::io::Read;
    let Ok(meta) = fs::metadata(path) else { return };
    if !meta.is_file() {
        return;
    }
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (d, body) = dialog(win, &name);
    let mut handled = false;
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "gif")
        && meta.len() <= 32 * 1024 * 1024
    {
        if let Some(filename) = path.to_str() {
            let pix =
                gdk_pixbuf_new_from_file_at_scale(s(filename).as_ptr(), 760, 480, 1, null_mut());
            if !pix.is_null() {
                add(body, gtk_image_new_from_pixbuf(pix), true);
                g_object_unref(pix);
                handled = true
            }
        }
    } else if matches!(
        ext.as_str(),
        "txt"
            | "md"
            | "rs"
            | "toml"
            | "csv"
            | "json"
            | "xml"
            | "css"
            | "js"
            | "log"
            | "py"
            | "ini"
            | "yaml"
            | "yml"
            | "sh"
            | "desktop"
            | "html"
    ) {
        let mut raw = Vec::new();
        if fs::File::open(path)
            .and_then(|f| f.take(262144).read_to_end(&mut raw))
            .is_ok()
            && !raw.contains(&0)
        {
            let view = gtk_text_view_new();
            gtk_text_view_set_editable(view, 0);
            gtk_text_view_set_cursor_visible(view, 0);
            gtk_text_view_set_wrap_mode(view, 3);
            let text = String::from_utf8_lossy(&raw);
            gtk_text_buffer_set_text(gtk_text_view_get_buffer(view), s(&text).as_ptr(), -1);
            let sc = gtk_scrolled_window_new(null_mut(), null_mut());
            gtk_container_add(sc, view);
            gtk_widget_set_size_request(sc, 640, 390);
            add(body, sc, true);
            if meta.len() > raw.len() as u64 {
                label(body, "Показаны первые 256 КБ", "description")
            }
            handled = true
        }
    }
    if !handled {
        gtk_widget_destroy(d);
        open(path, true);
        return;
    }
    label(body, &bytes(meta.len()), "description");
    gtk_dialog_add_button(d, s("Готово").as_ptr(), -6);
    gtk_dialog_add_button(d, s("Открыть").as_ptr(), -5);
    gtk_widget_show_all(d);
    let response = gtk_dialog_run(d);
    gtk_widget_destroy(d);
    if response == -5 {
        open(path, false)
    }
}
