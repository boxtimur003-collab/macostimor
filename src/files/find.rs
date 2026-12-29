//! GTK filter shared by the two views. Model paths are converted back before file operations.
use super::*;
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_tree_model_filter_new(model: Widget, root: Widget) -> Widget;
    fn gtk_tree_model_filter_set_visible_func(
        filter: Widget,
        cb: unsafe extern "C" fn(Widget, Widget, Widget) -> i32,
        data: Widget,
        free: unsafe extern "C" fn(Widget),
    );
    fn gtk_tree_model_filter_convert_path_to_child_path(f: Widget, p: Widget) -> Widget;
    fn gtk_tree_model_filter_refilter(filter: Widget);
    fn gtk_tree_model_get(model: Widget, iter: Widget, ...);
    fn gtk_tree_model_iter_n_children(model: Widget, parent: Widget) -> i32;
    fn gtk_label_set_text(w: Widget, v: Str);
    fn gtk_label_set_ellipsize(w: Widget, mode: i32);
    fn gtk_entry_set_width_chars(w: Widget, n: i32);
    fn gtk_tree_path_new_first() -> Widget;
    fn gtk_tree_view_get_selection(tree: Widget) -> Widget;
    fn gtk_tree_selection_path_is_selected(sel: Widget, path: Widget) -> i32;
    fn gtk_icon_view_path_is_selected(view: Widget, path: Widget) -> i32;
}
struct Query {
    needle: String,
    filter: Widget,
    status: Widget,
}
unsafe extern "C" fn drop_query(p: Widget) {
    drop(Box::from_raw(p.cast::<Query>()))
}
unsafe extern "C" fn matches_row(model: Widget, iter: Widget, p: Widget) -> i32 {
    let q = &*p.cast::<Query>();
    if q.needle.is_empty() {
        return 1;
    }
    let mut value = std::ptr::null_mut::<c_char>();
    gtk_tree_model_get(model, iter, 7i32, &mut value, -1i32);
    if value.is_null() {
        return 0;
    }
    let name = CStr::from_ptr(value).to_string_lossy();
    let matched = q.needle.split_whitespace().all(|word| name.contains(word));
    g_free(value.cast());
    matched as i32
}
pub(super) unsafe fn count(filter: Widget, status: Widget) {
    let n = gtk_tree_model_iter_n_children(filter, null_mut());
    gtk_label_set_text(status, s(&format!("{n}")).as_ptr())
}
unsafe extern "C" fn changed(entry: Widget, p: Widget) {
    let q = p.cast::<Query>();
    (*q).needle = normalized(&CStr::from_ptr(gtk_entry_get_text(entry)).to_string_lossy());
    let (filter, status) = ((*q).filter, (*q).status);
    gtk_tree_model_filter_refilter(filter);
    count(filter, status);
}
unsafe extern "C" fn clear(entry: Widget, _: Widget) {
    gtk_entry_set_text(entry, s("").as_ptr())
}
pub(super) unsafe fn selected(tab: &Tab, path: Widget) -> bool {
    if tab.list {
        gtk_tree_selection_path_is_selected(gtk_tree_view_get_selection(tab.tree), path) != 0
    } else {
        gtk_icon_view_path_is_selected(tab.view, path) != 0
    }
}
pub(super) unsafe fn index(filter: Widget, path: Widget) -> Option<usize> {
    let raw = gtk_tree_model_filter_convert_path_to_child_path(filter, path);
    if raw.is_null() {
        return None;
    }
    let idx = *gtk_tree_path_get_indices(raw);
    gtk_tree_path_free(raw);
    usize::try_from(idx).ok()
}
pub(super) unsafe fn make(
    model: Widget,
    b: *mut Browser,
) -> (Widget, Widget, Widget, Widget, Widget) {
    let row = gtk_box_new(0, 10);
    gtk_widget_set_name(row, s("path-row").as_ptr());
    let path = gtk_label_new(s("").as_ptr());
    gtk_label_set_xalign(path, 0.0);
    gtk_label_set_ellipsize(path, 2);
    gtk_widget_set_name(path, s("path-label").as_ptr());
    add(row, path, true);
    let status = gtk_label_new(s("").as_ptr());
    gtk_widget_set_name(status, s("tiny").as_ptr());
    add(row, status, false);
    let entry = gtk_search_entry_new();
    gtk_entry_set_placeholder_text(entry, s("Поиск в папке").as_ptr());
    gtk_entry_set_width_chars(entry, 16);

    let filter = gtk_tree_model_filter_new(model, null_mut());
    let pointer = Box::into_raw(Box::new(Query {
        needle: String::new(),
        filter,
        status,
    }))
    .cast();
    gtk_tree_model_filter_set_visible_func(filter, matches_row, pointer, drop_query);
    g_signal_connect_data(entry, s("changed").as_ptr(), changed, pointer, None, 0);
    g_signal_connect_data(entry, s("stop-search").as_ptr(), clear, null_mut(), None, 0);
    g_signal_connect_data(entry, s("activate").as_ptr(), enter, b.cast(), None, 0);
    (row, entry, path, status, filter)
}
unsafe extern "C" fn enter(entry: Widget, p: Widget) {
    let b = &mut *p.cast::<Browser>();
    let Some(t) = b.tabs.iter_mut().find(|t| t.entry == entry) else {
        return;
    };
    if gtk_tree_model_iter_n_children(t.filter, null_mut()) < 1 {
        return;
    }
    let path = gtk_tree_path_new_first();
    let hit = index(t.filter, path).and_then(|i| t.paths.get(i)).cloned();
    gtk_tree_path_free(path);
    if let Some(item) = hit {
        t.go(b.book, item)
    }
}
pub(super) unsafe fn path(t: &Tab, overflow: bool) {
    let title = if t.favorites {
        "С метками".to_owned()
    } else {
        let mut value = t
            .dir
            .strip_prefix(home())
            .map(|r| {
                if r.as_os_str().is_empty() {
                    "Домой".into()
                } else {
                    format!("Домой / {}", r.display())
                }
            })
            .unwrap_or_else(|_| t.dir.display().to_string());
        if overflow {
            value.push_str("   ·   Первые 5000")
        }
        value
    };
    let title = format!("{}    ·    {}", title, t.order.title());
    gtk_label_set_text(t.location, s(&title).as_ptr());
    gtk_widget_set_tooltip_text(t.location, s(&t.dir.to_string_lossy()).as_ptr());
    count(t.filter, t.status);
}
