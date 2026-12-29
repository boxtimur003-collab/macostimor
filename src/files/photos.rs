//! The viewer owns one decoded photo, even when browsing a large folder.
use super::*;
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_dialog_new() -> Widget;
    fn gtk_dialog_add_button(d: Widget, name: Str, response: i32) -> Widget;
    fn gtk_dialog_run(d: Widget) -> i32;
    fn gtk_dialog_get_content_area(d: Widget) -> Widget;
    fn gtk_window_set_transient_for(w: Widget, parent: Widget);
    fn gtk_image_new() -> Widget;
    fn gtk_image_set_from_pixbuf(img: Widget, pix: Widget);
    fn gtk_label_set_text(w: Widget, text: Str);
    fn gtk_widget_set_sensitive(w: Widget, sensitive: i32);
    fn gtk_adjustment_set_value(w: Widget, value: f64);
    fn gtk_scrolled_window_get_hadjustment(w: Widget) -> Widget;
    fn gtk_scrolled_window_get_vadjustment(w: Widget) -> Widget;
}
#[cfg_attr(target_os = "linux", link(name = "gdk-3"))]
extern "C" {
    fn gdk_screen_get_width(screen: Widget) -> i32;
}
#[cfg_attr(target_os = "linux", link(name = "gdk_pixbuf-2.0"))]
extern "C" {
    fn gdk_pixbuf_get_file_info(path: Str, w: *mut i32, h: *mut i32) -> Widget;
    fn gdk_pixbuf_new_from_file_at_scale(
        path: Str,
        w: i32,
        h: i32,
        keep: i32,
        error: Widget,
    ) -> Widget;
    fn gdk_pixbuf_apply_embedded_orientation(pix: Widget) -> Widget;
}
pub(super) fn supported(p: &Path) -> bool {
    matches!(
        p.extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "png" | "jpeg" | "jpg" | "bmp"
    )
}
fn album(paths: &[PathBuf], selected: &Path, filter: &str) -> (Vec<PathBuf>, usize) {
    let needle = normalized(filter);
    let mut photos: Vec<_> = paths
        .iter()
        .filter(|p| {
            if !supported(p) {
                return false;
            }
            if !needle.is_empty() {
                let name = normalized(&p.file_name().unwrap_or_default().to_string_lossy());
                if !needle.split_whitespace().all(|word| name.contains(word)) {
                    return false;
                }
            }
            p.is_file()
        })
        .cloned()
        .collect();
    let index = photos
        .iter()
        .position(|p| p == selected)
        .unwrap_or_else(|| {
            photos.insert(0, selected.to_owned());
            0
        });
    (photos, index)
}
fn dimensions(w: i32, h: i32, vw: i32, vh: i32, zoom: usize) -> Option<(i32, i32)> {
    if w <= 0 || h <= 0 || i64::from(w) * i64::from(h) > 64_000_000 {
        return None;
    }
    let fit = (vw as f64 / w as f64).min(vh as f64 / h as f64).min(1.);
    let k = (fit * [1., 1.5, 2., 3., 4.][zoom]).min(4096. / w.max(h) as f64);
    Some((
        ((w as f64 * k).round() as i32).max(1),
        ((h as f64 * k).round() as i32).max(1),
    ))
}
unsafe fn render(img: Widget, p: &Path, vw: i32, vh: i32, zoom: usize) -> Option<String> {
    let meta = fs::metadata(p).ok()?;
    if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
        return None;
    }
    let path = s(p.to_str()?);
    let (mut w, mut h) = (0, 0);
    if gdk_pixbuf_get_file_info(path.as_ptr(), &mut w, &mut h).is_null() {
        return None;
    }
    let (rw, rh) = dimensions(w, h, vw, vh, zoom)?;
    let pix = gdk_pixbuf_new_from_file_at_scale(path.as_ptr(), rw, rh, 1, null_mut());
    if pix.is_null() {
        return None;
    }
    let oriented = gdk_pixbuf_apply_embedded_orientation(pix);
    g_object_unref(pix);
    if oriented.is_null() {
        return None;
    }
    gtk_image_set_from_pixbuf(img, oriented);
    g_object_unref(oriented);
    Some(format!(
        "{w} × {h}    ·    {}    ·    {} %",
        bytes(meta.len()),
        (100. * rw.max(rh) as f64 / w.max(h) as f64).round()
    ))
}
pub(super) unsafe fn show(parent: Widget, paths: &[PathBuf], selected: &Path, query: &str) {
    let (photos, mut i) = album(paths, selected, query);
    let d = gtk_dialog_new();
    if !parent.is_null() {
        gtk_window_set_transient_for(d, parent);
    }
    gtk_window_set_position(d, 1);
    gtk_window_set_icon_name(d, s("timor-photos").as_ptr());
    gtk_widget_set_name(d, s("photo-viewer").as_ptr());
    let screen = gdk_screen_get_default();
    let vw = (gdk_screen_get_width(screen) - 100).clamp(360, 960);
    let vh = (gdk_screen_get_height(screen) - 212).clamp(220, 660);
    let area = gtk_dialog_get_content_area(d);
    let sc = gtk_scrolled_window_new(null_mut(), null_mut());
    gtk_widget_set_size_request(sc, vw, vh);
    gtk_widget_set_name(sc, s("photo-canvas").as_ptr());
    let img = gtk_image_new();
    gtk_container_add(sc, img);
    add(area, sc, true);
    let info = gtk_label_new(s("").as_ptr());
    gtk_widget_set_name(info, s("photo-info").as_ptr());
    add(area, info, false);
    let group = gtk_accel_group_new();
    gtk_window_add_accel_group(d, group);
    let button = |title: &str, id, keys: &[u32]| {
        let b = gtk_dialog_add_button(d, s(title).as_ptr(), id);
        for &k in keys {
            gtk_widget_add_accelerator(b, s("clicked").as_ptr(), group, k, 0, 1);
        }
        b
    };
    let prev = button("Назад", 1, &[0xff51, 0xff55]);
    let next = button("Далее", 2, &[0xff53, 0xff56]);
    let minus = button("−", 3, &[45, 0xffad]);
    button("Вписать", 4, &[48]);
    let plus = button("+", 5, &[61, 43, 0xffab]);
    button("В папку", 6, &[]);
    button("Закрыть", -6, &[]);
    g_object_unref(group);
    let mut zoom = 0;
    loop {
        let path = &photos[i];
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        gtk_window_set_title(d, s(&format!("Фотографии · {name}")).as_ptr());
        gtk_image_set_from_pixbuf(img, null_mut());
        let result = render(img, path, vw, vh, zoom);
        let status = result
            .as_deref()
            .unwrap_or("Не удалось открыть фото. Проверьте формат и размер файла.");
        gtk_label_set_text(
            info,
            s(&format!("{} из {}     ·     {status}", i + 1, photos.len())).as_ptr(),
        );
        gtk_widget_set_sensitive(prev, (i > 0) as i32);
        gtk_widget_set_sensitive(next, (i + 1 < photos.len()) as i32);
        gtk_widget_set_sensitive(minus, (zoom > 0) as i32);
        gtk_widget_set_sensitive(plus, (zoom < 4 && result.is_some()) as i32);
        gtk_widget_show_all(d);
        if zoom == 0 {
            gtk_adjustment_set_value(gtk_scrolled_window_get_hadjustment(sc), 0.);
            gtk_adjustment_set_value(gtk_scrolled_window_get_vadjustment(sc), 0.);
        }
        match gtk_dialog_run(d) {
            1 if i > 0 => {
                i -= 1;
                zoom = 0;
            }
            2 if i + 1 < photos.len() => {
                i += 1;
                zoom = 0;
            }
            3 if zoom > 0 => zoom -= 1,
            4 => zoom = 0,
            5 if zoom < 4 => zoom += 1,
            6 => {
                if let Some(dir) = path.parent() {
                    spawn("timor-files", &[], dir);
                }
                break;
            }
            _ => break,
        }
    }
    gtk_widget_destroy(d);
}
pub(crate) unsafe fn run() {
    if gtk_init_check(null_mut(), null_mut()) == 0 {
        return;
    }
    load_css();
    let input = env::args_os().nth(2).map(PathBuf::from);
    let dir = input
        .as_deref()
        .and_then(Path::parent)
        .map(Path::to_owned)
        .unwrap_or_else(|| xdg("PICTURES"));
    let mut items: Vec<_> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            !e.file_name().to_string_lossy().starts_with('.')
                && supported(&e.path())
                && e.path().is_file()
        })
        .take(5000)
        .map(|e| e.path())
        .collect();
    items.sort_by_cached_key(|p| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    if let Some(p) = input.as_ref().or_else(|| items.first()) {
        show(null_mut(), &items, p, "");
    } else {
        spawn("timor-files", &[], &dir);
    }
}
#[test]
fn scaled_photo_limits() {
    assert_eq!(dimensions(1920, 1080, 960, 660, 0), Some((960, 540)));
    assert_eq!(dimensions(1200, 2400, 960, 600, 2), Some((600, 1200)));
    assert_eq!(dimensions(12, 18, 900, 600, 0), Some((12, 18)));
    assert_eq!(dimensions(1, 60000, 960, 660, 0), Some((1, 660)));
    assert_eq!(dimensions(12000, 12000, 960, 660, 0), None);
    assert!(supported(Path::new("Фото.JPG")));
    assert!(!supported(Path::new("Фото.jpg.desktop")));
}
