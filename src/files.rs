//! Read-first file browser. Use GIO for default handlers and Thunar for mutations.
use super::*;
use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
};
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_init_check(a: Widget, b: Widget) -> i32;
    fn gtk_window_new(t: i32) -> Widget;
    fn gtk_button_new_with_label(t: Str) -> Widget;
    fn gtk_button_new_from_icon_name(t: Str, size: i32) -> Widget;
    fn gtk_notebook_new() -> Widget;
    fn gtk_notebook_append_page(n: Widget, c: Widget, label: Widget) -> i32;
    fn gtk_notebook_set_current_page(n: Widget, i: i32);
    fn gtk_notebook_set_scrollable(n: Widget, b: i32);
    fn gtk_notebook_get_current_page(n: Widget) -> i32;
    fn gtk_notebook_set_tab_label_text(n: Widget, c: Widget, t: Str);
    fn gtk_notebook_remove_page(n: Widget, i: i32);
    fn gtk_icon_view_new_with_model(m: Widget) -> Widget;
    fn gtk_icon_view_set_markup_column(v: Widget, i: i32);
    fn gtk_icon_view_set_pixbuf_column(v: Widget, i: i32);
    fn gtk_icon_view_set_item_width(v: Widget, i: i32);
    fn gtk_icon_view_get_cursor(v: Widget, path: *mut Widget, cell: Widget) -> i32;
    fn gtk_tree_path_get_indices(p: Widget) -> *mut i32;
    fn gtk_tree_path_free(p: Widget);
    fn gtk_tree_view_new_with_model(m: Widget) -> Widget;
    fn gtk_tree_view_get_cursor(v: Widget, path: *mut Widget, cell: Widget);
    fn gtk_tree_view_column_new() -> Widget;
    fn gtk_tree_view_column_set_title(c: Widget, t: Str);
    fn gtk_tree_view_column_set_expand(c: Widget, x: i32);
    fn gtk_tree_view_column_set_resizable(c: Widget, x: i32);
    fn gtk_tree_view_column_pack_start(c: Widget, r: Widget, x: i32);
    fn gtk_tree_view_column_add_attribute(c: Widget, r: Widget, a: Str, i: i32);
    fn gtk_tree_view_append_column(v: Widget, c: Widget) -> i32;
    fn gtk_cell_renderer_pixbuf_new() -> Widget;
    fn gtk_cell_renderer_text_new() -> Widget;
    fn gtk_notebook_set_show_tabs(n: Widget, b: i32);
    fn gtk_list_store_new(n: i32, ...) -> Widget;
    fn gtk_list_store_clear(m: Widget);
    fn gtk_list_store_insert_with_values(m: Widget, iter: Widget, position: i32, ...);
    fn gtk_icon_theme_get_default() -> Widget;
    fn gtk_icon_theme_load_icon(
        theme: Widget,
        name: Str,
        size: i32,
        flags: i32,
        error: Widget,
    ) -> Widget;
    fn gtk_main();
    fn gtk_main_quit();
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
}
#[cfg_attr(target_os = "linux", link(name = "gdk_pixbuf-2.0"))]
extern "C" {
    fn gdk_pixbuf_get_type() -> usize;
}
struct Tab {
    scroll: Widget,
    view: Widget,
    tree: Widget,
    stack: Widget,
    list: bool,
    model: Widget,
    dir: PathBuf,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    paths: Vec<PathBuf>,
    hidden: bool,
    favorites: bool,
}
const TAGS: [(&str, &str); 5] = [
    ("Снять метку", ""),
    ("Важное", "#e74a42"),
    ("Работа", "#2275db"),
    ("Личное", "#279672"),
    ("Потом", "#915bd4"),
];
fn labels_file() -> PathBuf {
    home().join(".config/timor/labels")
}
fn labels() -> HashMap<PathBuf, usize> {
    let raw = fs::read_to_string(labels_file()).unwrap_or_default();
    raw.lines()
        .filter_map(|row| {
            let (kind, p) = row.split_once('\t')?;
            let n = kind.parse::<usize>().ok()?;
            if n > 0 && n < TAGS.len() && Path::new(p).is_absolute() && !p.contains('\0') {
                Some((PathBuf::from(p), n))
            } else {
                None
            }
        })
        .collect()
}
fn annotate(path: &Path) {
    let Some(name) = path.to_str() else { return };
    if name.chars().any(|c| c.is_control()) {
        return;
    }
    let mut cmd = Command::new("zenity");
    cmd.args([
        "--list",
        "--title=Метка файла",
        "--column=Цвет",
        "--column=Метка",
        "--hide-column=1",
        "--print-column=1",
    ]);
    for (i, (text, _)) in TAGS.iter().enumerate() {
        cmd.arg(i.to_string()).arg(text);
    }
    let Ok(o) = cmd.output() else { return };
    if !o.status.success() {
        return;
    }
    let Ok(n) = String::from_utf8_lossy(&o.stdout).trim().parse::<usize>() else {
        return;
    };
    if n >= TAGS.len() {
        return;
    }
    let mut db = labels();
    if n == 0 {
        db.remove(path);
    } else {
        db.insert(path.to_owned(), n);
    }
    let file = labels_file();
    let tmp = file.with_extension(format!("tmp-{}", std::process::id()));
    if let Ok(mut f) = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
    {
        for (k, v) in db {
            if writeln!(f, "{}\t{}", v, k.display()).is_err() {
                return;
            }
        }
        if f.sync_all().is_ok() {
            drop(f);
            let _ = fs::rename(tmp, file);
        }
    }
}
fn markup(name: &str, tag: Option<usize>) -> String {
    let escaped = name
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    if let Some((_, color)) = tag.and_then(|n| TAGS.get(n)) {
        return format!("<span foreground='{color}'>●</span> {escaped}");
    }
    escaped
}
#[test]
fn label_text_is_literal() {
    assert_eq!(markup("x<&>", None), "x&lt;&amp;&gt;");
    assert!(markup("<b>", Some(2)).ends_with("&lt;b&gt;"));
}
fn icon(p: &Path) -> &'static str {
    if p.is_dir() {
        return "folder";
    }
    match p
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" | "webp" | "jpg" | "svg" | "jpeg" | "bmp" | "gif" => "image-x-generic",
        "mov" | "mkv" | "avi" | "mp4" | "webm" => "video-x-generic",
        "mp3" | "ogg" | "flac" | "wav" => "audio-x-generic",
        "xz" | "zip" | "7z" | "gz" | "tar" | "rar" => "package-x-generic",
        "pdf" => "application-pdf",
        _ => "text-x-generic",
    }
}
fn spawn(cmd: &str, args: &[&str], path: &Path) {
    let _ = Command::new(cmd).args(args).arg(path).spawn().map(|mut c| {
        std::thread::spawn(move || {
            let _ = c.wait();
        })
    });
}
fn open(p: &Path, preview: bool) {
    if preview {
        spawn("timor-preview", &[], p);
    } else if p
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("desktop"))
    {
        spawn("mousepad", &[], p);
    } else {
        spawn("gio", &["open"], p);
    }
}
fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_else(|| "/".into()))
}
fn xdg(kind: &str) -> PathBuf {
    Command::new("xdg-user-dir")
        .arg(kind)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|x| PathBuf::from(x.trim()))
        .filter(|d| d.is_dir())
        .unwrap_or_else(home)
}
#[cfg_attr(target_os = "linux", link(name = "glib-2.0"))]
extern "C" {
    fn g_date_time_new_from_unix_local(t: i64) -> Widget;
    fn g_date_time_format(dt: Widget, format: Str) -> *mut c_char;
    fn g_date_time_unref(dt: Widget);
    pub(super) fn g_free(p: Widget);
}
fn bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{n} Б");
    }
    if n < 1048576 {
        return format!("{:.1} КБ", n as f64 / 1024.);
    }
    if n < 1073741824 {
        return format!("{:.1} МБ", n as f64 / 1048576.);
    }
    format!("{:.1} ГБ", n as f64 / 1073741824.)
}
unsafe fn date(t: i64) -> String {
    let dt = g_date_time_new_from_unix_local(t);
    if dt.is_null() {
        return String::new();
    }
    let p = g_date_time_format(dt, s("%d.%m.%Y, %H:%M").as_ptr());
    g_date_time_unref(dt);
    if p.is_null() {
        return String::new();
    }
    let text = CStr::from_ptr(p).to_string_lossy().to_string();
    g_free(p.cast());
    text
}
#[test]
fn formats_size() {
    assert_eq!(bytes(32768), "32.0 КБ");
    assert_eq!(bytes(1073741824), "1.0 ГБ");
}
impl Tab {
    unsafe fn selected(&self) -> Option<PathBuf> {
        let mut ptr = null_mut();
        if self.list {
            gtk_tree_view_get_cursor(self.tree, &mut ptr, null_mut())
        } else {
            gtk_icon_view_get_cursor(self.view, &mut ptr, null_mut());
        }
        if ptr.is_null() {
            return None;
        }
        let i = *gtk_tree_path_get_indices(ptr);
        gtk_tree_path_free(ptr);
        self.paths.get(i as usize).cloned()
    }
    unsafe fn load(&mut self, n: Widget) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            let _ = Command::new("notify-send")
                .args(["Файлы", "Не удалось прочитать папку"])
                .spawn();
            return;
        };
        let tags = labels();
        let mut items = if self.favorites {
            tags.keys()
                .filter(|p| p.exists())
                .take(5001)
                .cloned()
                .collect()
        } else {
            entries
                .flatten()
                .filter(|e| self.hidden || !e.file_name().to_string_lossy().starts_with('.'))
                .map(|e| e.path())
                .take(5001)
                .collect::<Vec<_>>()
        };
        let overflow = items.len() > 5000;
        items.truncate(5000);
        items.sort_by_cached_key(|p| {
            (
                !p.is_dir(),
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase(),
            )
        });
        self.paths = items;
        gtk_list_store_clear(self.model);
        let mut cache = HashMap::new();
        let mut small_cache = HashMap::new();
        let dark = fs::read_to_string(home().join(".config/timor/active"))
            .unwrap_or_default()
            .trim()
            == "dark";
        for (index, p) in self.paths.iter().enumerate() {
            let symbol = icon(p);
            let pix = *cache.entry(symbol).or_insert_with(|| {
                gtk_icon_theme_load_icon(
                    gtk_icon_theme_get_default(),
                    s(symbol).as_ptr(),
                    58,
                    16,
                    null_mut(),
                )
            });
            let name = s(&markup(
                &p.file_name().unwrap_or_default().to_string_lossy(),
                tags.get(p).copied(),
            ));
            let kind = if symbol == "folder" {
                "Папка".to_owned()
            } else {
                p.extension()
                    .and_then(|v| v.to_str())
                    .unwrap_or("Файл")
                    .chars()
                    .take(9)
                    .collect::<String>()
                    .to_uppercase()
            };
            let meta = fs::symlink_metadata(p).ok();
            let size = meta
                .as_ref()
                .filter(|v| v.is_file())
                .map(|v| bytes(v.len()))
                .unwrap_or("—".into());
            let stamp = meta
                .as_ref()
                .and_then(|v| v.modified().ok())
                .and_then(|v| v.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|v| date(v.as_secs() as i64))
                .unwrap_or_default();
            let small = *small_cache.entry(symbol).or_insert_with(|| {
                gtk_icon_theme_load_icon(
                    gtk_icon_theme_get_default(),
                    s(symbol).as_ptr(),
                    17,
                    16,
                    null_mut(),
                )
            });
            let (stamp, size, kind) = (s(&stamp), s(&size), s(&kind));
            let stripe = s(if dark { "#323438" } else { "#eaebee" });
            let bg: Str = if index % 2 == 1 {
                stripe.as_ptr()
            } else {
                std::ptr::null()
            };
            gtk_list_store_insert_with_values(
                self.model,
                null_mut(),
                -1,
                0i32,
                name.as_ptr(),
                1i32,
                pix,
                2i32,
                stamp.as_ptr(),
                3i32,
                size.as_ptr(),
                4i32,
                kind.as_ptr(),
                5i32,
                small,
                6i32,
                bg,
                -1i32,
            );
        }
        for pix in cache.values().chain(small_cache.values()) {
            if !pix.is_null() {
                g_object_unref(*pix)
            }
        }
        let name = if self.favorites {
            "С метками".into()
        } else if self.dir == home() {
            "Домой".into()
        } else {
            self.dir
                .file_name()
                .unwrap_or(self.dir.as_os_str())
                .to_string_lossy()
        };
        let caption = format!(
            "{}    {}{}",
            name.chars().take(32).collect::<String>(),
            self.paths.len(),
            if overflow { "+" } else { "" }
        );
        gtk_notebook_set_tab_label_text(n, self.scroll, s(&caption).as_ptr());
        gtk_widget_set_tooltip_text(self.view, s(&self.dir.to_string_lossy()).as_ptr());
        gtk_widget_grab_focus(if self.list { self.tree } else { self.view });
    }
    unsafe fn go(&mut self, n: Widget, p: PathBuf) {
        if !p.is_dir() {
            open(&p, false);
            return;
        }
        if fs::read_dir(&p).is_err() {
            spawn("thunar", &[], &p);
            return;
        }
        self.favorites = false;
        if p != self.dir {
            self.back.push(self.dir.clone());
            self.forward.clear();
            self.dir = p;
        }
        self.load(n);
    }
}
struct Browser {
    book: Widget,
    tabs: Vec<Tab>,
}
unsafe fn tab(b: *mut Browser, folder: PathBuf) {
    let n = (*b).book;
    let model = gtk_list_store_new(
        7,
        64usize,
        gdk_pixbuf_get_type(),
        64usize,
        64usize,
        64usize,
        gdk_pixbuf_get_type(),
        64usize,
    );
    let tree = gtk_tree_view_new_with_model(model);
    for (col, name) in [(0, "Имя"), (2, "Дата изменения"), (3, "Размер"), (4, "Тип")]
    {
        let c = gtk_tree_view_column_new();
        gtk_tree_view_column_set_title(c, s(name).as_ptr());
        gtk_tree_view_column_set_resizable(c, 1);
        if col == 0 {
            gtk_tree_view_column_set_expand(c, 1);
            let r = gtk_cell_renderer_pixbuf_new();
            gtk_tree_view_column_pack_start(c, r, 0);
            gtk_tree_view_column_add_attribute(c, r, s("pixbuf").as_ptr(), 5);
            gtk_tree_view_column_add_attribute(c, r, s("cell-background").as_ptr(), 6);
        }
        let r = gtk_cell_renderer_text_new();
        gtk_tree_view_column_pack_start(c, r, 1);
        gtk_tree_view_column_add_attribute(
            c,
            r,
            s(if col == 0 { "markup" } else { "text" }).as_ptr(),
            col,
        );
        gtk_tree_view_column_add_attribute(c, r, s("cell-background").as_ptr(), 6);
        gtk_tree_view_append_column(tree, c);
    }
    let cb: unsafe extern "C" fn(Widget, Widget, Widget, Widget) = row_activated;
    g_signal_connect_data(
        tree,
        s("row-activated").as_ptr(),
        std::mem::transmute::<
            unsafe extern "C" fn(Widget, Widget, Widget, Widget),
            unsafe extern "C" fn(Widget, Widget),
        >(cb),
        b.cast(),
        None,
        0,
    );
    let view = gtk_icon_view_new_with_model(model);
    g_object_unref(model);
    gtk_icon_view_set_markup_column(view, 0);
    gtk_icon_view_set_pixbuf_column(view, 1);
    gtk_icon_view_set_item_width(view, 114);
    let stack = gtk_stack_new();
    let grid = gtk_scrolled_window_new(null_mut(), null_mut());
    gtk_container_add(grid, view);
    let table = gtk_scrolled_window_new(null_mut(), null_mut());
    gtk_container_add(table, tree);
    gtk_stack_add_titled(stack, table, s("list").as_ptr(), s("Список").as_ptr());
    gtk_stack_add_titled(stack, grid, s("grid").as_ptr(), s("Значки").as_ptr());
    let scroll = stack;
    let idx = gtk_notebook_append_page(n, scroll, gtk_label_new(s("Файлы").as_ptr()));
    gtk_widget_show_all(scroll);
    gtk_notebook_set_current_page(n, idx);
    let item: unsafe extern "C" fn(Widget, Widget, Widget) = activated;
    g_signal_connect_data(
        view,
        s("item-activated").as_ptr(),
        std::mem::transmute::<
            unsafe extern "C" fn(Widget, Widget, Widget),
            unsafe extern "C" fn(Widget, Widget),
        >(item),
        b.cast(),
        None,
        0,
    );
    let mut t = Tab {
        scroll,
        view,
        tree,
        stack,
        list: true,
        model,
        dir: folder,
        back: vec![],
        forward: vec![],
        paths: vec![],
        hidden: false,
        favorites: false,
    };
    t.load(n);
    (*b).tabs.push(t);
    gtk_notebook_set_show_tabs(n, ((*b).tabs.len() > 1) as i32);
}
unsafe extern "C" fn row_activated(view: Widget, tree: Widget, _: Widget, data: Widget) {
    activated(view, tree, data);
}
unsafe extern "C" fn activated(view: Widget, tree: Widget, data: Widget) {
    let b = &mut *data.cast::<Browser>();
    let i = *gtk_tree_path_get_indices(tree) as usize;
    if let Some(t) = b.tabs.iter_mut().find(|t| t.view == view || t.tree == view) {
        if let Some(p) = t.paths.get(i).cloned() {
            t.go(b.book, p);
        }
    }
}
struct Action {
    browser: *mut Browser,
    action: &'static str,
}
unsafe extern "C" fn action(_: Widget, data: Widget) {
    let a = &*data.cast::<Action>();
    let b = &mut *a.browser;
    let n = b.book;
    let i = gtk_notebook_get_current_page(n);
    if i < 0 {
        return;
    }
    let count = b.tabs.len();
    let Some(t) = b.tabs.get_mut(i as usize) else {
        return;
    };
    match a.action {
        "layout" => {
            t.list = !t.list;
            settings::gtk_stack_set_visible_child_name(
                t.stack,
                s(if t.list { "list" } else { "grid" }).as_ptr(),
            );
            gtk_widget_grab_focus(if t.list { t.tree } else { t.view })
        }
        "tag" => {
            if let Some(p) = t.selected() {
                annotate(&p);
                t.load(n);
            }
        }
        "favorites" => {
            t.favorites = !t.favorites;
            t.load(n)
        }
        "new" => {
            let dir = t.dir.clone();
            tab(a.browser, dir);
        }
        "close" => {
            if count > 1 {
                b.tabs.remove(i as usize);
                gtk_notebook_remove_page(n, i);
                gtk_notebook_set_show_tabs(n, (b.tabs.len() > 1) as i32);
            } else {
                gtk_main_quit();
            }
        }
        "up" => {
            if let Some(p) = t.dir.parent() {
                t.go(n, p.to_owned())
            }
        }
        "back" => {
            if t.favorites {
                t.favorites = false;
                t.load(n);
                return;
            }
            if let Some(d) = t.back.pop() {
                t.forward.push(t.dir.clone());
                t.dir = d;
                t.load(n)
            }
        }
        "next" => {
            if let Some(d) = t.forward.pop() {
                t.back.push(t.dir.clone());
                t.dir = d;
                t.load(n)
            }
        }
        "preview" => {
            if let Some(p) = t.selected() {
                if p.is_dir() {
                    t.go(n, p)
                } else {
                    open(&p, true)
                }
            }
        }
        "hidden" => {
            t.hidden = !t.hidden;
            t.load(n)
        }
        "refresh" => t.load(n),
        "home" => t.go(n, home()),
        "trash" => spawn("thunar", &[], Path::new("trash:///")),
        "edit" => match t.selected() {
            Some(p) => spawn("thunar", &["--select"], &p),
            None => spawn("thunar", &[], &t.dir),
        },
        "search" => spawn("catfish", &["--path"], &t.dir),
        _ => t.go(n, xdg(a.action)),
    }
}
unsafe extern "C" fn quit(_: Widget, _: Widget) {
    gtk_main_quit()
}
unsafe extern "C" fn release(data: Widget, _: Widget) {
    drop(Box::from_raw(data.cast::<Action>()))
}
pub unsafe fn run() {
    if gtk_init_check(null_mut(), null_mut()) == 0 {
        return;
    }
    load_css();
    let win = gtk_window_new(0);
    gtk_window_set_default_size(win, 940, 590);
    gtk_window_set_position(win, 1);
    gtk_window_set_title(win, s("Файлы").as_ptr());
    gtk_window_set_icon_name(win, s("timor-files").as_ptr());
    let accel = gtk_accel_group_new();
    gtk_window_add_accel_group(win, accel);
    g_object_unref(accel);
    let row = gtk_box_new(0, 0);
    gtk_container_add(win, row);
    let side = gtk_box_new(1, 4);
    gtk_container_set_border_width(side, 12);
    gtk_widget_set_name(side, s("locations").as_ptr());
    gtk_widget_set_size_request(side, 178, -1);
    add(row, side, false);
    let column = gtk_box_new(1, 0);
    add(row, column, true);
    let titlebar = gtk_box_new(0, 0);
    let tools = settings::header(win, titlebar, 202);
    let book = gtk_notebook_new();
    gtk_notebook_set_scrollable(book, 1);
    add(column, book, true);
    let mut browser = Box::new(Browser { book, tabs: vec![] });
    let ptr = &mut *browser as *mut Browser;
    let bind = |button: Widget, id: &'static str, key: u32, mods: u32| {
        let value = Box::into_raw(Box::new(Action {
            browser: ptr,
            action: id,
        }));
        g_signal_connect_data(
            button,
            s("clicked").as_ptr(),
            action,
            value.cast(),
            Some(release),
            0,
        );
        if key != 0 {
            gtk_widget_add_accelerator(button, s("clicked").as_ptr(), accel, key, mods, 1);
        }
    };
    label(side, "Места", "section");
    for (name, id) in [
        ("Домой", "home"),
        ("С метками", "favorites"),
        ("Рабочий стол", "DESKTOP"),
        ("Документы", "DOCUMENTS"),
        ("Загрузки", "DOWNLOAD"),
        ("Изображения", "PICTURES"),
        ("Видео", "VIDEOS"),
        ("Музыка", "MUSIC"),
        ("Корзина", "trash"),
    ] {
        let button = gtk_button_new_with_label(s(name).as_ptr());
        add(side, button, false);
        bind(button, id, 0, 0);
    }
    for (id, name, icon, key, mods) in [
        ("back", "Назад", "go-previous-symbolic", 0xff51, 8),
        ("next", "Вперёд", "go-next-symbolic", 0xff53, 8),
        ("up", "Выше", "go-up-symbolic", 0xff52, 8),
        ("layout", "Список или значки", "view-list-symbolic", 49, 4),
        ("refresh", "Обновить", "view-refresh-symbolic", 0xffc2, 0),
        ("tag", "Цветная метка", "starred-symbolic", 100, 4),
        ("new", "Новая вкладка", "tab-new-symbolic", 116, 4),
        ("close", "Закрыть вкладку", "window-close-symbolic", 119, 4),
        ("hidden", "Скрытые файлы", "view-reveal-symbolic", 104, 4),
        (
            "preview",
            "Быстрый просмотр · Пробел",
            "document-preview-symbolic",
            32,
            0,
        ),
        ("search", "Найти", "system-search-symbolic", 102, 4),
        (
            "edit",
            "Управление файлами и дисками в Thunar",
            "folder-open-symbolic",
            101,
            4,
        ),
    ] {
        let button = gtk_button_new_from_icon_name(s(icon).as_ptr(), 1);
        gtk_widget_set_tooltip_text(button, s(name).as_ptr());
        if id == "layout" {
            let name = gtk_label_new(s("Файлы").as_ptr());
            gtk_label_set_xalign(name, 0.0);
            gtk_widget_set_name(name, s("top-title").as_ptr());
            add(tools, name, true);
        }
        add(tools, button, false);
        bind(button, id, key, mods);
    }
    g_signal_connect_data(win, s("destroy").as_ptr(), quit, null_mut(), None, 0);
    let start = env::args_os()
        .nth(2)
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(home);
    tab(ptr, start);
    gtk_widget_show_all(titlebar);
    gtk_widget_show_all(win);
    gtk_main();
}
