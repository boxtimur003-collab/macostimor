//! Sidebar navigation and appearance controls for the native settings window.
use super::*;
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_stack_set_transition_duration(stack: Widget, ms: u32);
    fn gtk_window_set_titlebar(win: Widget, bar: Widget);
    fn gtk_header_bar_new() -> Widget;
    fn gtk_header_bar_set_show_close_button(bar: Widget, v: i32);
    fn gtk_header_bar_set_has_subtitle(bar: Widget, v: i32);
    fn gtk_header_bar_set_custom_title(bar: Widget, title: Widget);
    fn gtk_header_bar_set_decoration_layout(bar: Widget, layout: Str);
    pub(super) fn gtk_stack_set_visible_child_name(stack: Widget, name: Str);
    fn gtk_button_clicked(b: Widget);
    fn gtk_widget_set_sensitive(w: Widget, on: i32);
    fn gtk_label_set_text(w: Widget, text: Str);
    fn gtk_scrolled_window_set_policy(w: Widget, x: i32, y: i32);
    fn gtk_button_new_from_icon_name(t: Str, size: i32) -> Widget;
    fn gtk_widget_set_visual(w: Widget, v: Widget);
    fn gtk_scale_new_with_range(orient: i32, min: f64, max: f64, step: f64) -> Widget;
    fn gtk_scale_set_draw_value(w: Widget, on: i32);
    fn gtk_range_get_value(w: Widget) -> f64;
    fn gtk_range_set_value(w: Widget, v: f64);
    fn gtk_file_chooser_button_new(title: Str, action: i32) -> Widget;
    fn gtk_file_filter_new() -> Widget;
    fn gtk_file_filter_add_mime_type(filter: Widget, mime: Str);
    fn gtk_file_chooser_set_filter(chooser: Widget, filter: Widget);
    fn gtk_file_chooser_get_filename(chooser: Widget) -> *mut std::os::raw::c_char;
    fn gtk_image_set_from_pixbuf(img: Widget, pix: Widget);
    fn gtk_image_set_from_file(img: Widget, path: Str);
}
#[cfg_attr(target_os = "linux", link(name = "gdk-3"))]
extern "C" {
    fn gdk_screen_get_rgba_visual(screen: Widget) -> Widget;
}
struct Section(&'static str, &'static str, &'static [(usize, usize)]);
static SECTIONS: &[Section] = &[
    Section("Wi-Fi", "network-wireless", &[(7, 0), (3, 0)]),
    Section("Bluetooth", "bluetooth", &[(7, 1), (3, 1), (7, 2)]),
    Section("Сеть", "network-wired", &[(3, 0), (7, 3)]),
    Section(
        "Аккумулятор",
        "battery-good",
        &[(6, 1), (2, 5), (7, 4), (7, 5), (7, 6)],
    ),
    Section(
        "Основные",
        "timor-settings",
        &[(5, 5), (5, 2), (5, 3), (7, 7), (6, 2), (6, 0)],
    ),
    Section("Дисплеи", "video-display", &[(3, 3), (7, 8), (5, 0)]),
    Section("Обои", "timor-photos", &[(1, 5)]),
    Section("Оформление", "preferences-desktop-theme", &[(2, 3)]),
    Section(
        "Рабочий стол и Dock",
        "preferences-desktop",
        &[(2, 4), (7, 9), (5, 0), (5, 3)],
    ),
    Section(
        "Уведомления",
        "preferences-desktop-notification",
        &[(5, 4), (7, 10)],
    ),
    Section("Звук", "audio-volume-high", &[(3, 2), (5, 0)]),
    Section("Клавиатура", "input-keyboard", &[(3, 4), (4, 5)]),
    Section("Мышь и трекпад", "input-mouse", &[(3, 5)]),
    Section(
        "Приложения",
        "timor-grid",
        &[(5, 1), (0, 0), (0, 1), (0, 2), (0, 3), (0, 4), (0, 5)],
    ),
    Section(
        "Инструменты",
        "timor-calendar",
        &[(4, 0), (4, 1), (4, 2), (4, 3), (4, 4), (6, 3)],
    ),
    Section(
        "Блокировка экрана",
        "system-lock-screen",
        &[(7, 11), (6, 4), (6, 5)],
    ),
    Section("Виджеты", "preferences-desktop", &[(7, 9)]),
];
const WALLS: [&str; 4] = ["silk", "day", "night", "prism"];
fn path(id: &str) -> String {
    format!("/usr/share/backgrounds/timor/thumb-{id}.png")
}
unsafe fn button(name: &str, tip: &str) -> Widget {
    let b = gtk_button_new();
    gtk_widget_set_name(b, s(name).as_ptr());
    gtk_widget_set_tooltip_text(b, s(tip).as_ptr());
    b
}
unsafe fn bind(b: Widget, t: &'static Tile) {
    g_signal_connect_data(
        b,
        s("clicked").as_ptr(),
        clicked,
        t as *const Tile as Widget,
        None,
        0,
    );
}
unsafe fn row(parent: Widget, t: &'static Tile) {
    let b = button("tile", t.1);
    let r = gtk_box_new(0, 10);
    gtk_container_add(b, r);
    add(r, gtk_image_new_from_icon_name(s(t.2).as_ptr(), 1), false);
    let title = gtk_label_new(s(t.0).as_ptr());
    gtk_label_set_xalign(title, 0.0);
    add(r, title, true);
    label(r, t.1, "description");
    label(r, "›", "arrow");
    bind(b, t);
    add(parent, b, false);
}
pub(super) unsafe fn activate_link(b: Widget) {
    gtk_button_clicked(b);
}
unsafe extern "C" fn open_section(_: Widget, link: Widget) {
    activate_link(link)
}
struct History {
    past: Vec<usize>,
    current: usize,
    future: Vec<usize>,
}
impl History {
    fn go(&mut self, where_to: usize) {
        match where_to {
            100 => {
                if let Some(prev) = self.past.pop() {
                    self.future.push(self.current);
                    self.current = prev
                }
            }
            101 => {
                if let Some(next) = self.future.pop() {
                    self.past.push(self.current);
                    self.current = next
                }
            }
            n if n < SECTIONS.len() && n != self.current => {
                self.past.push(self.current);
                self.future.clear();
                self.current = n;
            }
            _ => {}
        }
    }
}
struct Navigation {
    prefs: Vec<Vec<(usize, Widget)>>,
    visited: std::cell::Cell<u32>,
    history: History,
    links: Vec<Widget>,
    arrows: [Widget; 2],
    entry: Widget,
    title: Widget,
    stack: Widget,
}
impl Navigation {
    unsafe fn update(&self) {
        let n = self.history.current;
        let mask = self.visited.get();
        preferences::visit(&self.prefs[n], mask & (1 << n) == 0);
        self.visited.set(mask | (1 << n));
        if n == 16 {
            widgets::reload();
        }

        gtk_stack_set_visible_child_name(self.stack, s(&n.to_string()).as_ptr());
        gtk_label_set_text(self.title, s(SECTIONS[n].0).as_ptr());
        for (i, b) in self.links.iter().enumerate() {
            gtk_widget_set_name(*b, s(if i == n { "selected" } else { "choice" }).as_ptr());
        }
        gtk_widget_set_sensitive(self.arrows[0], (!self.history.past.is_empty()) as i32);
        gtk_widget_set_sensitive(self.arrows[1], (!self.history.future.is_empty()) as i32);
    }
}
unsafe extern "C" fn navigate(b: Widget, data: Widget) {
    let nav = &mut *data.cast::<Navigation>();
    let Some(dest) = nav
        .links
        .iter()
        .position(|v| *v == b)
        .or_else(|| nav.arrows.iter().position(|v| *v == b).map(|i| 100 + i))
    else {
        return;
    };
    gtk_entry_set_text(nav.entry, s("").as_ptr());
    nav.history.go(dest);
    nav.update();
}
unsafe extern "C" fn release_nav(_: Widget, data: Widget) {
    drop(Box::from_raw(data.cast::<Navigation>()));
}
unsafe fn named_box(name: &str, d: i32, g: i32) -> Widget {
    let w = gtk_box_new(d, g);
    gtk_widget_set_name(w, s(name).as_ptr());
    w
}
pub(super) unsafe fn transparent(win: Widget) {
    let visual = gdk_screen_get_rgba_visual(gdk_screen_get_default());
    if !visual.is_null() {
        gtk_widget_set_visual(win, visual)
    }
}
pub(super) unsafe fn header(win: Widget, parent: Widget, width: i32) -> Widget {
    let visual = gdk_screen_get_rgba_visual(gdk_screen_get_default());
    if !visual.is_null() {
        gtk_widget_set_visual(win, visual);
    }
    gtk_widget_set_name(win, s("system-window").as_ptr());
    gtk_widget_set_name(parent, s("windowbar").as_ptr());
    let bar = gtk_header_bar_new();
    gtk_widget_set_name(bar, s("lamps").as_ptr());
    gtk_header_bar_set_has_subtitle(bar, 0);
    gtk_header_bar_set_show_close_button(bar, 1);
    gtk_header_bar_set_decoration_layout(bar, s("close,minimize,maximize:").as_ptr());
    gtk_header_bar_set_custom_title(bar, gtk_label_new(s("").as_ptr()));
    gtk_widget_set_size_request(bar, width, 40);
    add(parent, bar, false);
    let right = named_box("bar-right", 0, 6);
    add(parent, right, true);
    gtk_window_set_titlebar(win, parent);
    right
}
pub(super) unsafe fn scroll(child: Widget) -> Widget {
    let w = gtk_scrolled_window_new(null_mut(), null_mut());
    gtk_scrolled_window_set_policy(w, 2, 1);
    gtk_container_add(w, child);
    w
}
pub(super) fn density() -> u8 {
    std::fs::read_to_string(layout::dir().join("opacity"))
        .ok()
        .and_then(|v| v.trim().parse::<u8>().ok())
        .filter(|v| (60..=100).contains(v))
        .unwrap_or(97)
}
pub(super) unsafe fn set_density(data: Widget, amount: f64) {
    let css = s(&format!(
        "#sidebar,#lamps,#locations {{background-color:alpha(@theme_bg_color,{:.2});}}",
        amount / 100.
    ));
    gtk_css_provider_load_from_data(data, css.as_ptr(), -1, null_mut());
}
unsafe extern "C" fn opacity(w: Widget, data: Widget) {
    set_density(data, gtk_range_get_value(w));
}
unsafe extern "C" fn save_alpha(w: Widget, _: Widget) {
    if let Some(home) = std::env::var_os("HOME") {
        let dir = std::path::PathBuf::from(home).join(".config/timor");
        let _ = std::fs::write(
            dir.join("opacity"),
            format!("{:.0}", gtk_range_get_value(w)),
        );
    }
}
unsafe fn appearance(page: Widget) {
    let options = named_box("group", 0, 8);
    gtk_container_set_border_width(options, 12);
    add(page, options, false);
    label(options, "Вид", "title");
    let space = gtk_box_new(0, 0);
    add(options, space, true);
    for (t, name, id) in [
        (&PAGES[1].2[2], "Светлое", "light"),
        (&PAGES[1].2[3], "Тёмное", "dark"),
        (&PAGES[2].2[0], "Автоматически", "auto"),
    ] {
        let b = button("swatch", t.1);
        let item = gtk_box_new(1, 5);
        gtk_container_add(b, item);
        let file = format!("/usr/share/timor/{id}.svg");
        add(item, gtk_image_new_from_file(s(&file).as_ptr()), false);
        let text = gtk_label_new(s(name).as_ptr());
        gtk_widget_set_name(text, s("tiny").as_ptr());
        add(item, text, false);
        bind(b, t);
        add(options, b, false);
    }
    let panel = named_box("group", 1, 10);
    gtk_container_set_border_width(panel, 13);
    add(page, panel, false);
    let r = gtk_box_new(0, 8);
    add(panel, r, false);
    label(r, "Плотность фона", "title");
    add(r, gtk_box_new(0, 0), true);
    let slider = gtk_scale_new_with_range(0, 60., 100., 1.);
    gtk_scale_set_draw_value(slider, 0);
    gtk_widget_set_size_request(slider, 213, 28);
    add(r, slider, false);
    let level = density();
    gtk_range_set_value(slider, level as f64);
    let css = gtk_css_provider_new();
    gtk_style_context_add_provider_for_screen(gdk_screen_get_default(), css, 640);
    g_signal_connect_data(slider, s("value-changed").as_ptr(), opacity, css, None, 0);
    g_signal_connect_data(
        slider,
        s("destroy").as_ptr(),
        save_alpha,
        null_mut(),
        None,
        0,
    );
    opacity(slider, css);
    g_object_unref(css);
    label(
        panel,
        "Плотность боковых панелей в настройках и «Файлах»",
        "description",
    );
    label(page, "Тема", "section");
    accents(page);
}
unsafe extern "C" fn sample(_: Widget, data: Widget) {
    let (preview, caption, i) = *data.cast::<(Widget, Widget, usize)>();
    gtk_image_set_from_file(preview, s(&path(WALLS[i])).as_ptr());
    let t = walls()[i];
    gtk_label_set_text(caption, s(t.0).as_ptr());
    clicked(null_mut(), t as *const Tile as Widget);
}
unsafe extern "C" fn free_sample(data: Widget, _: Widget) {
    drop(Box::from_raw(data.cast::<(Widget, Widget, usize)>()));
}
fn walls() -> [&'static Tile; 4] {
    [
        &PAGES[7].2[12],
        &PAGES[1].2[0],
        &PAGES[1].2[1],
        &PAGES[2].2[1],
    ]
}
#[cfg_attr(target_os = "linux", link(name = "gdk_pixbuf-2.0"))]
extern "C" {
    fn gdk_pixbuf_new_from_file_at_scale(
        file: Str,
        w: i32,
        h: i32,
        keep: i32,
        error: Widget,
    ) -> Widget;
}
unsafe fn show_photo(preview: Widget, caption: Widget, filename: &str) -> bool {
    if !std::path::Path::new(filename).is_absolute() || filename.contains(['\n', '\0']) {
        return false;
    }
    let pix = gdk_pixbuf_new_from_file_at_scale(s(filename).as_ptr(), 192, 108, 1, null_mut());
    if pix.is_null() {
        return false;
    }
    gtk_image_set_from_pixbuf(preview, pix);
    g_object_unref(pix);
    gtk_label_set_text(caption, s("Свой фон").as_ptr());
    true
}
unsafe extern "C" fn photo_selected(chooser: Widget, data: Widget) {
    let (preview, caption, _) = *data.cast::<(Widget, Widget, usize)>();
    let ptr = gtk_file_chooser_get_filename(chooser);
    if ptr.is_null() {
        return;
    }
    let path = CStr::from_ptr(ptr).to_string_lossy().into_owned();
    files::g_free(ptr.cast());
    if show_photo(preview, caption, &path) {
        std::thread::spawn(move || {
            let _ = Command::new("timor-look").args(["custom", &path]).status();
        });
    } else {
        gtk_label_set_text(caption, s("Не удалось открыть фото").as_ptr());
    }
}
unsafe fn wallpapers(page: Widget) {
    let saved = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config/timor"));
    let mut custom = String::new();
    let mut current = 0;
    if let Some(dir) = saved {
        let selection = std::fs::read_to_string(dir.join("wall")).unwrap_or_default();
        if selection.starts_with('/') {
            custom = selection.trim_end_matches('\n').to_owned();
        }
        current = WALLS
            .iter()
            .position(|v| *v == selection.trim())
            .unwrap_or_else(|| {
                if std::fs::read_to_string(dir.join("active"))
                    .unwrap_or_default()
                    .trim()
                    == "dark"
                {
                    2
                } else {
                    0
                }
            });
    }
    let hero = named_box("group", 0, 16);
    gtk_container_set_border_width(hero, 14);
    add(page, hero, false);
    let preview = gtk_image_new_from_file(s(&path(WALLS[current])).as_ptr());
    add(hero, preview, false);
    let text = gtk_box_new(1, 8);
    add(hero, text, true);
    let caption = gtk_label_new(s(walls()[current].0).as_ptr());
    if !custom.is_empty() {
        show_photo(preview, caption, &custom);
    }
    gtk_label_set_xalign(caption, 0.0);
    add(text, caption, false);
    label(text, "Все рабочие пространства", "description");
    let auto = button("tile", "День с 07 до 19 часов");
    gtk_container_add(auto, gtk_label_new(s("Автоматически").as_ptr()));
    bind(auto, &PAGES[2].2[0]);
    add(text, auto, false);
    label(page, "Коллекция", "section");
    let line = gtk_box_new(0, 8);
    gtk_box_set_homogeneous(line, 1);
    add(page, line, false);
    for (i, t) in walls().iter().enumerate() {
        let b = button("swatch", t.1);
        let item = gtk_box_new(1, 5);
        gtk_container_add(b, item);
        let image = gtk_image_new_from_file(
            s(&format!(
                "/usr/share/backgrounds/timor/small-{}.png",
                WALLS[i]
            ))
            .as_ptr(),
        );
        add(item, image, false);
        add(item, gtk_label_new(s(t.0).as_ptr()), false);
        g_signal_connect_data(
            b,
            s("clicked").as_ptr(),
            sample,
            Box::into_raw(Box::new((preview, caption, i))).cast(),
            Some(free_sample),
            0,
        );
        add(line, b, true);
    }
    label(page, "Ваши фото", "section");
    let picker = gtk_file_chooser_button_new(s("Выбрать изображение").as_ptr(), 0);
    let filter = gtk_file_filter_new();
    for mime in ["image/png", "image/jpeg", "image/webp"] {
        gtk_file_filter_add_mime_type(filter, s(mime).as_ptr());
    }
    gtk_file_chooser_set_filter(picker, filter);
    g_signal_connect_data(
        picker,
        s("file-set").as_ptr(),
        photo_selected,
        Box::into_raw(Box::new((preview, caption, 0usize))).cast(),
        Some(free_sample),
        0,
    );
    add(page, picker, false);
}
#[cfg_attr(target_os = "linux", link(name = "gobject-2.0"))]
extern "C" {
    fn g_object_get_data(w: Widget, k: Str) -> Widget;
    fn g_object_set_data(w: Widget, k: Str, v: Widget);
}
pub(super) unsafe fn show_dock(win: Widget) {
    let link = g_object_get_data(win, c"timor-dock-link".as_ptr());
    if !link.is_null() {
        activate_link(link)
    }
}
pub(super) unsafe fn fill(win: Widget, dock: bool) {
    let headerbox = gtk_box_new(0, 0);
    let width = 232;
    let titlebar = header(win, headerbox, width);
    let arrows = ["go-previous-symbolic", "go-next-symbolic"]
        .map(|v| gtk_button_new_from_icon_name(s(v).as_ptr(), 1));
    for a in arrows {
        add(titlebar, a, false);
    }
    let title = gtk_label_new(s("").as_ptr());
    gtk_widget_set_name(title, s("top-title").as_ptr());
    add(titlebar, title, false);
    let root = gtk_box_new(0, 0);
    gtk_container_add(win, root);
    let side = named_box("sidebar", 1, 9);
    gtk_widget_set_size_request(side, width, -1);
    add(root, side, false);
    let entry = gtk_search_entry_new();
    gtk_entry_set_placeholder_text(entry, s("Поиск").as_ptr());
    add(side, entry, false);
    let menu = named_box("menu", 1, 1);
    add(side, scroll(menu), true);
    let stack = gtk_stack_new();
    gtk_stack_set_transition_type(stack, 1);
    gtk_stack_set_transition_duration(stack, 155);
    add(root, stack, true);
    let list = gtk_box_new(1, 6);
    gtk_container_set_border_width(list, 14);
    let results = scroll(list);
    add(root, results, true);
    let empty = gtk_label_new(s("Ничего не найдено").as_ptr());
    add(list, empty, false);
    let mut search = Box::new(Search {
        normal: stack,
        results,
        empty,
        sections: Vec::new(),
        rows: Vec::new(),
    });
    let section_hits = gtk_box_new(1, 2);
    add(list, section_hits, false);
    for t in PAGES.iter().flat_map(|p| p.2.iter()) {
        let b = button("result", t.1);
        let r = gtk_box_new(0, 10);
        gtk_container_add(b, r);
        add(r, gtk_image_new_from_icon_name(s(t.2).as_ptr(), 1), false);
        label(r, t.0, "title");
        label(r, t.1, "description");
        bind(b, t);
        add(list, b, false);
        search.rows.push((t, b));
    }
    let mut nav = Box::new(Navigation {
        prefs: vec![vec![]; SECTIONS.len()],
        visited: std::cell::Cell::new(0),
        links: vec![null_mut(); SECTIONS.len()],
        arrows,
        entry,
        title,
        stack,
        history: History {
            past: vec![],
            current: if dock {
                8
            } else if std::env::args().nth(1).as_deref() == Some("--widgets") {
                16
            } else {
                6
            },
            future: vec![],
        },
    });
    let user = std::env::var("USER").unwrap_or_else(|_| "Пользователь".into());
    let r = named_box("account", 0, 9);
    let av = gtk_image_new_from_icon_name(s("avatar-default").as_ptr(), 5);
    add(r, av, false);
    let info = gtk_box_new(1, 1);
    label(info, &user, "title");
    label(info, "Локальная учётная запись", "tiny");
    add(r, info, false);
    add(menu, r, false);
    for i in [0, 1, 2, 3, 4, 5, 6, 7, 8, 16, 9, 10, 11, 12, 13, 14, 15] {
        let section = &SECTIONS[i];
        if [0, 4, 9, 13].contains(&i) {
            let gap = gtk_box_new(0, 0);
            gtk_widget_set_size_request(gap, 1, 11);
            add(menu, gap, false);
        }
        let b = button("choice", section.0);
        let r = gtk_box_new(0, 8);
        gtk_container_add(b, r);
        add(
            r,
            if std::path::Path::new(&format!("/usr/share/timor/nav{i}.svg")).is_file() {
                gtk_image_new_from_file(s(&format!("/usr/share/timor/nav{i}.svg")).as_ptr())
            } else {
                gtk_image_new_from_icon_name(s(section.1).as_ptr(), 1)
            },
            false,
        );
        label(r, section.0, "nav-title");
        add(menu, b, false);
        nav.links[i] = b;
        let hit = button("result", section.0);
        let line = gtk_box_new(0, 10);
        gtk_container_add(hit, line);
        add(
            line,
            gtk_image_new_from_file(s(&format!("/usr/share/timor/nav{i}.svg")).as_ptr()),
            false,
        );
        label(line, section.0, "title");
        add(line, gtk_box_new(0, 0), true);
        label(line, "Раздел настроек  ›", "description");
        add(section_hits, hit, false);
        g_signal_connect_data(hit, s("clicked").as_ptr(), open_section, b, None, 0);
        search
            .sections
            .push((preferences::search_terms(i, section.0), hit, b));
        let page = named_box("page", 1, 8);
        gtk_container_set_border_width(page, 18);
        gtk_stack_add_titled(
            stack,
            scroll(page),
            s(&i.to_string()).as_ptr(),
            s(section.0).as_ptr(),
        );
        if i == 16 {
            widgets::gallery(page);
            continue;
        }
        if i == 6 {
            wallpapers(page);
            continue;
        } else if i == 7 {
            appearance(page)
        }
        nav.prefs[i] = preferences::create(page, i);
        if i == 8 {
            let shortcuts = named_box("group", 1, 0);
            add(page, shortcuts, false);
            row(shortcuts, &PAGES[7].2[9]);
        }

        if i == 7 {
            continue;
        }
        let group = named_box("group", 1, 0);
        let mut used = false;
        for &(p, k) in section.2 {
            if matches!(
                (i, p, k),
                (0, 7, 0)
                    | (1, 7, 1)
                    | (3, 7, 4..=6)
                    | (4, 5, 5)
                    | (5, 7, 8)
                    | (8, 7, 9)
                    | (9, 7, 10)
            ) {
                continue;
            }
            row(group, &PAGES[p].2[k]);
            used = true;
        }
        if used && !nav.prefs[i].is_empty() && i != 2 && i != 15 {
            preferences::advanced(page, group);
        } else {
            add(page, group, false);
        }
    }
    g_object_set_data(win, c"timor-dock-link".as_ptr(), nav.links[8]);
    let search_data = Box::into_raw(search).cast();
    let data = Box::into_raw(nav);
    for &b in (*data).links.iter().chain(arrows.iter()) {
        g_signal_connect_data(b, s("clicked").as_ptr(), navigate, data.cast(), None, 0);
    }
    g_signal_connect_data(
        win,
        s("destroy").as_ptr(),
        release_nav,
        data.cast(),
        None,
        0,
    );
    g_signal_connect_data(
        entry,
        s("changed").as_ptr(),
        filter,
        search_data,
        Some(release_search),
        0,
    );
    g_signal_connect_data(
        entry,
        s("activate").as_ptr(),
        open_result,
        search_data,
        None,
        0,
    );
    g_signal_connect_data(
        entry,
        s("stop-search").as_ptr(),
        clear_search,
        null_mut(),
        None,
        0,
    );
    gtk_widget_show_all(headerbox);
    gtk_widget_show_all(root);
    gtk_widget_set_visible(results, 0);
    (*data).update();
    gtk_window_present(win);
}
#[test]
fn pages_and_history() {
    for s in SECTIONS {
        for &(p, i) in s.2 {
            assert!(PAGES[p].2.get(i).is_some());
        }
    }
    let mut h = History {
        past: vec![],
        current: 6,
        future: vec![],
    };
    h.go(7);
    h.go(100);
    assert_eq!(h.current, 6);
    h.go(101);
    assert_eq!(h.current, 7);
    h.go(100);
    h.go(3);
    h.go(101);
    assert_eq!(h.current, 3);
}
