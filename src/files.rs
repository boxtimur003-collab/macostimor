//! Native file browser with per-tab search, sheet dialogs and non-replacing operations.
mod dialogs;
mod find;
pub(super) mod photos;
use super::*;
use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
};
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_scrolled_window_set_policy(w: Widget, x: i32, y: i32);
    fn gtk_init_check(a: Widget, b: Widget) -> i32;
    fn gtk_window_new(t: i32) -> Widget;
    fn gtk_stack_add_named(stack: Widget, child: Widget, name: Str);
    fn gtk_stack_set_visible_child(stack: Widget, child: Widget);
    fn gtk_widget_destroy(w: Widget);
    fn gtk_widget_get_mapped(w: Widget) -> i32;
    fn gtk_tree_view_set_enable_search(w: Widget, yes: i32);
    fn gtk_icon_view_set_selection_mode(w: Widget, mode: i32);
    fn gtk_label_set_ellipsize(w: Widget, mode: i32);
    fn gtk_widget_has_focus(w: Widget) -> i32;
    fn gtk_label_set_text(w: Widget, t: Str);
    fn gtk_editable_copy_clipboard(w: Widget);
    fn gtk_editable_paste_clipboard(w: Widget);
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
struct TabNav {
    places: Vec<(Widget, Option<PathBuf>)>,
    entry: Widget,
    entries: Widget,
    title: Widget,
    current: std::cell::Cell<Option<usize>>,
    caption: std::cell::RefCell<String>,
}
impl TabNav {
    unsafe fn show(&self) {
        gtk_stack_set_visible_child(self.entries, self.entry);
        gtk_label_set_text(self.title, s(&self.caption.borrow()).as_ptr());
        for (i, (b, _)) in self.places.iter().enumerate() {
            gtk_widget_set_name(
                *b,
                s(if self.current.get() == Some(i) {
                    "place-active"
                } else {
                    "place"
                })
                .as_ptr(),
            )
        }
    }
}
unsafe extern "C" fn mapped(_: Widget, p: Widget) {
    (*p.cast::<TabNav>()).show()
}
unsafe extern "C" fn dispose_nav(p: Widget, _: Widget) {
    drop(std::rc::Rc::from_raw(p.cast::<TabNav>()))
}
struct Tab {
    nav: std::rc::Rc<TabNav>,
    entry: Widget,
    location: Widget,
    status: Widget,
    filter: Widget,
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
    order: Order,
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
fn annotate(path: &Path, n: usize) {
    if path
        .to_str()
        .is_none_or(|name| name.chars().any(|c| c.is_control()))
        || n >= TAGS.len()
    {
        return;
    }
    let mut db = labels();
    if n == 0 {
        db.remove(path);
    } else {
        db.insert(path.to_owned(), n);
    }
    persist_labels(db);
}
fn persist_labels(db: HashMap<PathBuf, usize>) {
    let file = labels_file();
    if let Some(parent) = file.parent() {
        if fs::create_dir_all(parent).is_err() {
            return;
        }
    }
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
fn retarget(old: &Path, new: &Path, db: &mut HashMap<PathBuf, usize>) {
    let moved = db
        .iter()
        .filter_map(|(path, &v)| {
            Some((
                path.clone(),
                if path == old {
                    new.to_owned()
                } else {
                    new.join(path.strip_prefix(old).ok()?)
                },
                v,
            ))
        })
        .collect::<Vec<_>>();
    for (before, after, v) in moved {
        db.remove(&before);
        db.insert(after, v);
    }
}
#[test]
fn nested_labels() {
    let a = Path::new("one");
    let b = Path::new("two");
    let mut tags = HashMap::from([
        (a.to_owned(), 1),
        (a.join("notes"), 3),
        (PathBuf::from("other"), 4),
    ]);
    retarget(a, b, &mut tags);
    assert_eq!(tags.get(b), Some(&1));
    assert_eq!(tags.get(&b.join("notes")), Some(&3));
    assert_eq!(tags.len(), 3);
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
pub(super) fn open(p: &Path, preview: bool) {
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
#[derive(Clone, Copy, PartialEq)]
enum Order {
    Name,
    Recent,
    Size,
    Kind,
}
impl Order {
    fn title(self) -> &'static str {
        match self {
            Self::Name => "Имя",
            Self::Recent => "Сначала новые",
            Self::Size => "Сначала крупные",
            Self::Kind => "Тип",
        }
    }
    fn key(self, p: &Path) -> (bool, String, std::cmp::Reverse<u64>, String) {
        let meta = p.metadata().ok();
        let file = !meta.as_ref().is_some_and(|m| m.is_dir());
        let kind = if file && self == Self::Kind {
            p.extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
        } else {
            String::new()
        };
        let value = match self {
            Self::Size if file => meta.map(|m| m.len()).unwrap_or_default(),
            Self::Recent => meta
                .and_then(|m| m.modified().ok())
                .and_then(|d| d.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or_default(),
            _ => 0,
        };
        (
            file,
            kind,
            std::cmp::Reverse(value),
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase(),
        )
    }
}
#[test]
fn file_order() {
    let dir = env::temp_dir().join(format!(
        "timor-order-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let a = dir.join("a.png");
    let z = dir.join("z.JPG");
    fs::write(&a, b"1").unwrap();
    fs::write(&z, b"22").unwrap();
    assert!(Order::Name.key(&dir) < Order::Name.key(&a));
    assert!(Order::Name.key(&a) < Order::Name.key(&z));
    assert!(Order::Size.key(&z) < Order::Size.key(&a));
    assert!(Order::Kind.key(&z) < Order::Kind.key(&a));
    fs::remove_file(a).unwrap();
    fs::remove_file(z).unwrap();
    fs::remove_dir(dir).unwrap();
}
impl Tab {
    unsafe fn view_photo(&self, win: Widget, p: &Path) {
        let query = CStr::from_ptr(gtk_entry_get_text(self.entry))
            .to_string_lossy()
            .into_owned();
        photos::show(win, &self.paths, p, &query);
    }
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
        let i = if find::selected(self, ptr) {
            find::index(self.filter, ptr)
        } else {
            None
        };
        gtk_tree_path_free(ptr);
        i.and_then(|i| self.paths.get(i)).cloned()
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
        items.sort_by_cached_key(|p| self.order.key(p));
        gtk_entry_set_text(self.entry, s("").as_ptr());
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
            let key = s(&normalized(
                &p.file_name().unwrap_or_default().to_string_lossy(),
            ));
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
                7i32,
                key.as_ptr(),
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
        *self.nav.caption.borrow_mut() = name.chars().take(32).collect();
        self.nav.current.set(if self.favorites {
            Some(1)
        } else {
            self.nav
                .places
                .iter()
                .position(|(_, p)| p.as_ref() == Some(&self.dir))
        });
        if gtk_widget_get_mapped(self.scroll) != 0 {
            self.nav.show()
        }
        find::path(self, overflow);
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
    places: Vec<(Widget, Option<PathBuf>)>,
    title: Widget,
    entries: Widget,
    win: Widget,
    clipboard: Option<PathBuf>,
    notice: Widget,
    book: Widget,
    tabs: Vec<Tab>,
}
unsafe fn tab(b: *mut Browser, folder: PathBuf) {
    let n = (*b).book;
    let model = gtk_list_store_new(
        8,
        64usize,
        gdk_pixbuf_get_type(),
        64usize,
        64usize,
        64usize,
        gdk_pixbuf_get_type(),
        64usize,
        64usize,
    );
    let (path_row, entry, location, status, filter) = find::make(model, b);
    let tree = gtk_tree_view_new_with_model(filter);
    gtk_tree_view_set_enable_search(tree, 0);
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
    let view = gtk_icon_view_new_with_model(filter);
    g_object_unref(filter);
    g_object_unref(model);
    gtk_icon_view_set_selection_mode(view, 1);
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
    let scroll = gtk_box_new(1, 0);
    add(scroll, path_row, false);
    add(scroll, stack, true);
    let nav = std::rc::Rc::new(TabNav {
        places: (*b).places.clone(),
        entries: (*b).entries,
        entry,
        title: (*b).title,
        current: std::cell::Cell::new(None),
        caption: std::cell::RefCell::new(String::new()),
    });
    gtk_stack_add_named(nav.entries, entry, s(&format!("entry-{entry:p}")).as_ptr());
    gtk_widget_show_all(entry);
    g_signal_connect_data(
        scroll,
        s("map").as_ptr(),
        mapped,
        std::rc::Rc::into_raw(nav.clone()).cast_mut().cast(),
        Some(dispose_nav),
        0,
    );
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
        nav,
        entry,
        location,
        status,
        filter,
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
        order: Order::Name,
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
    if let Some(t) = b.tabs.iter_mut().find(|t| t.view == view || t.tree == view) {
        if let Some(p) = find::index(t.filter, tree)
            .and_then(|i| t.paths.get(i))
            .cloned()
        {
            if photos::supported(&p) && p.is_file() {
                t.view_photo(b.win, &p);
            } else {
                t.go(b.book, p);
            }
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
    let win = b.win;
    let Some(t) = b.tabs.get_mut(i as usize) else {
        return;
    };
    if gtk_widget_has_focus(t.entry) != 0 {
        match a.action {
            "copy" => return gtk_editable_copy_clipboard(t.entry),
            "paste" => return gtk_editable_paste_clipboard(t.entry),
            "preview" => return,
            _ => {}
        }
    }
    match a.action {
        "folder" => {
            if t.favorites {
                dialogs::error(win, "Сначала откройте нужную папку.");
                return;
            }
            if let Some(path) = dialogs::ask(win, "Новая папка", "Новая папка", &t.dir, "Создать")
            {
                match fs::create_dir(&path) {
                    Ok(()) => t.load(n),
                    Err(e) => dialogs::error(win, file_ops::explain(&e)),
                }
            }
        }
        "rename" => {
            let Some(old) = t.selected() else {
                dialogs::error(win, "Выберите файл или папку.");
                return;
            };
            let Some(name) = old.file_name().and_then(|v| v.to_str()) else {
                return;
            };
            let Some(dir) = old.parent() else { return };
            if let Some(path) = dialogs::ask(win, "Переименовать", name, dir, "Переименовать")
            {
                if let Err(e) = file_ops::rename(&old, &path) {
                    dialogs::error(win, file_ops::explain(&e));
                    return;
                }
                let mut db = labels();
                retarget(&old, &path, &mut db);
                persist_labels(db);
                if b.clipboard.as_ref() == Some(&old) {
                    b.clipboard = Some(path.clone());
                }
                for tab in &mut b.tabs {
                    if let Ok(rel) = tab.dir.strip_prefix(&old) {
                        tab.dir = path.join(rel);
                    }
                    for item in tab.back.iter_mut().chain(tab.forward.iter_mut()) {
                        if let Ok(rel) = item.strip_prefix(&old) {
                            *item = path.join(rel)
                        }
                    }
                    if tab.dir == dir || tab.dir.starts_with(&path) || tab.favorites {
                        tab.load(n)
                    }
                }
            }
        }
        "copy" | "duplicate" | "paste" => {
            let src = if a.action == "paste" {
                b.clipboard.clone()
            } else {
                t.selected()
            };
            let Some(src) = src else {
                dialogs::error(
                    win,
                    if a.action == "paste" {
                        "Сначала скопируйте файл в этом окне."
                    } else {
                        "Выберите файл."
                    },
                );
                return;
            };
            if !fs::symlink_metadata(&src).is_ok_and(|m| m.is_file()) {
                dialogs::error(
                    win,
                    "Для копирования папок и ссылок откройте дополнительные операции через Ctrl+E.",
                );
                return;
            }
            if a.action == "copy" {
                let name = src.file_name().unwrap_or_default().to_string_lossy();
                gtk_label_set_text(
                    b.notice,
                    s(&format!(
                        "Скопировано в этом окне  ·  {}     Вставить  Ctrl+V",
                        name.chars().take(40).collect::<String>()
                    ))
                    .as_ptr(),
                );
                b.clipboard = Some(src);
                return;
            }
            if t.favorites && a.action == "paste" {
                dialogs::error(win, "Откройте папку для вставки.");
                return;
            }
            let folder = if a.action == "duplicate" {
                src.parent().unwrap_or(&t.dir)
            } else {
                &t.dir
            };
            let Some(name) = file_ops::suggest(folder, &src) else {
                dialogs::error(win, "Не удалось подобрать имя копии.");
                return;
            };
            if let Some(dest) = dialogs::ask(win, "Сохранить копию", &name, folder, "Скопировать")
            {
                match dialogs::copy(win, &src, &dest) {
                    Ok(()) => {
                        t.load(n);
                        gtk_label_set_text(b.notice, s("Копия сохранена").as_ptr());
                    }
                    Err(e) => dialogs::error(win, file_ops::explain(&e)),
                }
            }
        }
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
                if let Some(n_tag) = dialogs::tag(win, &p) {
                    annotate(&p, n_tag);
                    t.load(n)
                }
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
                gtk_widget_destroy(t.entry);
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
                    if photos::supported(&p) {
                        t.view_photo(win, &p)
                    } else {
                        dialogs::preview(win, &p)
                    }
                }
            }
        }
        "hidden" => {
            t.hidden = !t.hidden;
            t.load(n)
        }
        "sort" => {
            if let Some(order) = dialogs::sort_order(win, t.order) {
                let query = CStr::from_ptr(gtk_entry_get_text(t.entry)).to_owned();
                t.order = order;
                t.load(n);
                gtk_entry_set_text(t.entry, query.as_ptr());
            }
        }
        "refresh" => t.load(n),
        "home" => t.go(n, home()),
        "trash" => spawn("thunar", &[], Path::new("trash:///")),
        "edit" => match t.selected() {
            Some(p) => spawn("thunar", &["--select"], &p),
            None => spawn("thunar", &[], &t.dir),
        },
        "search" => gtk_widget_grab_focus(t.entry),
        _ => t.go(n, xdg(a.action)),
    }
}
unsafe extern "C" fn quit(_: Widget, _: Widget) {
    gtk_main_quit()
}
unsafe extern "C" fn release(data: Widget, _: Widget) {
    drop(Box::from_raw(data.cast::<Action>()))
}
unsafe fn side_button(name: &str, icon: &str) -> Widget {
    let b = gtk_button_new();
    let row = gtk_box_new(0, 9);
    gtk_container_add(b, row);
    let pic = gtk_image_new_from_icon_name(s(icon).as_ptr(), 1);
    gtk_widget_set_name(pic, s("place-icon").as_ptr());
    add(row, pic, false);
    label(row, name, "place-title");
    b
}
pub unsafe fn run() {
    if gtk_init_check(null_mut(), null_mut()) == 0 {
        return;
    }
    load_css();
    let win = gtk_window_new(0);
    gtk_window_set_default_size(
        win,
        946,
        (gdk_screen_get_height(gdk_screen_get_default()) - 154).clamp(466, 686),
    );
    gtk_window_set_position(win, 1);
    gtk_window_set_title(win, s("Файлы").as_ptr());
    gtk_window_set_icon_name(win, s("timor-files").as_ptr());
    let accel = gtk_accel_group_new();
    gtk_window_add_accel_group(win, accel);
    g_object_unref(accel);
    let row = gtk_box_new(0, 0);
    gtk_container_add(win, row);
    let side = gtk_box_new(1, 1);
    gtk_container_set_border_width(side, 12);
    gtk_widget_set_name(side, s("locations").as_ptr());
    gtk_widget_set_size_request(side, 178, -1);
    let list = gtk_scrolled_window_new(null_mut(), null_mut());
    gtk_scrolled_window_set_policy(list, 2, 1);
    gtk_container_add(list, side);
    gtk_widget_set_size_request(list, 202, -1);
    add(row, list, false);
    let column = gtk_box_new(1, 0);
    add(row, column, true);
    let titlebar = gtk_box_new(0, 0);
    let tools = settings::header(win, titlebar, 202);
    let book = gtk_notebook_new();
    gtk_notebook_set_scrollable(book, 1);
    add(column, book, true);
    let notice = gtk_label_new(
        s("Пробел   Просмотр       Ctrl+C / Ctrl+V   Копия       F2   Переименовать").as_ptr(),
    );
    gtk_widget_set_name(notice, s("file-footer").as_ptr());
    add(column, notice, false);
    let entries = gtk_stack_new();
    add(side, entries, false);
    let heading = gtk_label_new(s("Файлы").as_ptr());
    gtk_label_set_ellipsize(heading, 3);
    gtk_label_set_xalign(heading, 0.);
    gtk_widget_set_name(heading, s("top-title").as_ptr());
    let mut browser = Box::new(Browser {
        title: heading,
        places: vec![],
        entries,
        book,
        win,
        notice,
        clipboard: None,
        tabs: vec![],
    });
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
        let icon = match id {
            "home" => "user-home-symbolic",
            "favorites" => "starred-symbolic",
            "DESKTOP" => "user-desktop-symbolic",
            "DOCUMENTS" => "folder-documents-symbolic",
            "DOWNLOAD" => "folder-download-symbolic",
            "PICTURES" => "folder-pictures-symbolic",
            "VIDEOS" => "folder-videos-symbolic",
            "MUSIC" => "folder-music-symbolic",
            _ => "user-trash-symbolic",
        };
        let button = side_button(name, icon);
        let place = match id {
            "home" => Some(home()),
            "favorites" | "trash" => None,
            _ => Some(xdg(id)),
        };
        browser.places.push((button, place));
        add(side, button, false);
        bind(button, id, 0, 0);
    }
    for (id, name, icon, key, mods) in [
        (
            "folder",
            "Новая папка · Ctrl+Shift+N",
            "folder-new-symbolic",
            110,
            5,
        ),
        (
            "rename",
            "Переименовать · F2",
            "document-edit-symbolic",
            0xffbf,
            0,
        ),
        (
            "copy",
            "Копировать файл · Ctrl+C",
            "edit-copy-symbolic",
            99,
            4,
        ),
        (
            "paste",
            "Вставить файл · Ctrl+V",
            "edit-paste-symbolic",
            118,
            4,
        ),
        (
            "duplicate",
            "Дублировать файл · Ctrl+Shift+D",
            "edit-copy-symbolic",
            100,
            5,
        ),
        ("back", "Назад", "go-previous-symbolic", 0xff51, 8),
        ("next", "Вперёд", "go-next-symbolic", 0xff53, 8),
        ("up", "Выше", "go-up-symbolic", 0xff52, 8),
        ("layout", "Список или значки", "view-list-symbolic", 49, 4),
        (
            "sort",
            "Сортировка · Ctrl+2",
            "view-sort-ascending-symbolic",
            50,
            4,
        ),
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
        if id == "layout" {
            add(tools, heading, true);
        }
        if matches!(
            id,
            "folder" | "rename" | "copy" | "paste" | "duplicate" | "hidden" | "edit" | "tag"
        ) {
            let text = match id {
                "folder" => "Новая папка",
                "rename" => "Переименовать",
                "copy" => "Копировать",
                "paste" => "Вставить",
                "duplicate" => "Дублировать",
                "hidden" => "Скрытые файлы",
                "edit" => "Другие операции",
                _ => "Метка",
            };
            let item = side_button(text, icon);
            if id == "folder" {
                label(side, "Действия", "section");
            }
            add(side, item, false);
            bind(item, id, key, mods);
            gtk_widget_set_tooltip_text(item, s(name).as_ptr());
        } else {
            let button = gtk_button_new_from_icon_name(s(icon).as_ptr(), 1);
            gtk_widget_set_tooltip_text(button, s(name).as_ptr());
            add(tools, button, false);
            bind(button, id, key, mods);
        }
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
