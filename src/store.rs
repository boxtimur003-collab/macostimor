//! Native application store. Keep GTK on the main thread and bound the rendered list.
mod model;
use super::*;
use model::*;
use std::cell::{Cell, RefCell};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_init_check(a: Widget, b: Widget) -> i32;
    fn gtk_window_new(t: i32) -> Widget;
    fn gtk_main();
    fn gtk_main_quit();
    fn gtk_button_new_with_label(text: Str) -> Widget;
    fn gtk_label_set_ellipsize(w: Widget, mode: i32);
    fn gtk_label_set_text(w: Widget, text: Str);
    fn gtk_image_set_pixel_size(img: Widget, n: i32);
    fn gtk_widget_set_sensitive(w: Widget, v: i32);
    fn gtk_widget_destroy(w: Widget);
    fn gtk_container_foreach(
        parent: Widget,
        cb: unsafe extern "C" fn(Widget, Widget),
        data: Widget,
    );
    fn gtk_scrolled_window_get_vadjustment(w: Widget) -> Widget;
    fn gtk_adjustment_set_value(w: Widget, value: f64);
    fn gtk_accel_group_new() -> Widget;
    fn gtk_window_add_accel_group(win: Widget, a: Widget);
    fn gtk_widget_add_accelerator(
        w: Widget,
        signal: Str,
        group: Widget,
        key: u32,
        mods: u32,
        flags: u32,
    );
}
#[cfg_attr(target_os = "linux", link(name = "glib-2.0"))]
extern "C" {
    fn g_timeout_add(ms: u32, cb: unsafe extern "C" fn(Widget) -> i32, data: Widget) -> u32;
    fn g_source_remove(id: u32) -> i32;
}

const PAGES_STORE: [(&str, &str); 4] = [
    ("Обзор", "view-grid-symbolic"),
    ("Каталог", "system-search-symbolic"),
    ("Установлено", "folder-download-symbolic"),
    ("Обновления", "software-update-available-symbolic"),
];
const BUILTIN: &[(&str, &str, &str, &[&str])] = &[
    (
        "Файлы",
        "Папки, метки и быстрый просмотр",
        "timor-files",
        &["timor-files"],
    ),
    (
        "Фотографии",
        "Просмотр и масштабирование снимков",
        "timor-photos",
        &["timor-center", "--photos"],
    ),
    ("Firefox ESR", "Браузер", "firefox-esr", &["firefox-esr"]),
    (
        "Медиаплеер",
        "Видео и музыка",
        "timor-video",
        &["celluloid"],
    ),
    (
        "Заметки",
        "Записи на рабочем столе",
        "timor-notes",
        &["xfce4-notes"],
    ),
    ("Календарь", "Планы на день", "timor-calendar", &["orage"]),
    (
        "Текстовый редактор",
        "Документы и исходный код",
        "accessories-text-editor",
        &["mousepad"],
    ),
    (
        "Калькулятор",
        "Обычные и научные вычисления",
        "accessories-calculator",
        &["galculator"],
    ),
    (
        "Архивы",
        "Упаковка и извлечение файлов",
        "package-x-generic",
        &["engrampa"],
    ),
    (
        "Копии данных",
        "Резервное копирование документов",
        "document-save-as",
        &["deja-dup"],
    ),
];
#[derive(Clone)]
enum Action {
    Page(usize),
    Offset(usize),
    Refresh,
    Fetch,
    Check,
    Link(String),
    Launch(Vec<String>),
    Package(&'static str, String),
}
enum Reply {
    Local(Local),
    Catalogue(Option<Apps>),
    Updates(Updates),
    Finished(bool),
}
struct Data {
    local: Option<Local>,
    catalogue: Option<Apps>,
    updates: Option<Updates>,
    status: String,
    pending: Option<Receiver<Reply>>,
    page: usize,
    offset: usize,
}
struct Ui {
    list: Widget,
    scroll: Widget,
    entry: Widget,
    title: Widget,
    status: Widget,
    space: Widget,
    tabs: RefCell<Vec<Widget>>,
    state: RefCell<Data>,
    timer: Cell<u32>,
}
struct Binding {
    ui: *const Ui,
    action: Action,
}
unsafe extern "C" fn free_binding(p: Widget, _: Widget) {
    drop(Box::from_raw(p.cast::<Binding>()));
}
unsafe extern "C" fn clear_item(w: Widget, _: Widget) {
    gtk_widget_destroy(w)
}
unsafe extern "C" fn close(_: Widget, _: Widget) {
    gtk_main_quit()
}
unsafe extern "C" fn typed(_: Widget, p: Widget) {
    let ui = &*p.cast::<Ui>();
    ui.state.borrow_mut().offset = 0;
    ui.draw();
}
unsafe extern "C" fn click(_: Widget, p: Widget) {
    let binding = &*p.cast::<Binding>();
    let ui = &*binding.ui;
    let action = binding.action.clone();
    ui.handle(action)
}
unsafe extern "C" fn poll(p: Widget) -> i32 {
    let ui = &*p.cast::<Ui>();
    let mut state = ui.state.borrow_mut();
    let result = state.pending.as_ref().unwrap().try_recv();
    if matches!(result, Err(TryRecvError::Empty)) {
        return 1;
    }
    state.pending = None;
    ui.timer.set(0);
    state.status.clear();
    match result {
        Ok(Reply::Local(l)) => {
            state.local = Some(l);
        }
        Ok(Reply::Catalogue(result)) => {
            if result.is_none() {
                state.status =
                    "Каталог недоступен. Проверьте подключение и повторите загрузку.".into();
            }
            if result.is_some() {
                state.catalogue = result;
            }
        }
        Ok(Reply::Updates(result)) => {
            state.updates = Some(result);
        }
        Ok(Reply::Finished(false)) => {
            state.status = "Не удалось запустить терминал.".into();
        }
        Ok(Reply::Finished(true)) => {
            state.updates = None;
            drop(state);
            ui.start(
                "Проверяем установленные приложения…",
                move || Reply::Local(local()),
            );
            return 0;
        }
        Err(_) => state.status = "Не удалось выполнить операцию.".into(),
    }
    drop(state);
    ui.draw();
    0
}
unsafe fn text(parent: Widget, value: &str, style: &str) -> Widget {
    let w = gtk_label_new(s(value).as_ptr());
    gtk_label_set_xalign(w, 0.);
    gtk_label_set_ellipsize(w, 3);
    gtk_widget_set_name(w, s(style).as_ptr());
    gtk_widget_set_tooltip_text(w, s(value).as_ptr());
    add(parent, w, false);
    w
}
unsafe fn image(parent: Widget, icon: &str, size: i32) {
    let img = gtk_image_new_from_icon_name(s(icon).as_ptr(), 6);
    gtk_image_set_pixel_size(img, size);
    add(parent, img, false);
}
fn launch(args: &[&str]) -> Action {
    Action::Launch(args.iter().map(|s| s.to_string()).collect())
}
impl Ui {
    unsafe fn start(&self, message: &str, job: impl FnOnce() -> Reply + Send + 'static) {
        if self.timer.get() != 0 {
            return;
        }
        let (tx, rx) = channel();
        {
            let mut data = self.state.borrow_mut();
            data.pending = Some(rx);
            data.status = message.into();
        }
        std::thread::spawn(move || {
            let _ = tx.send(job());
        });
        self.timer.set(g_timeout_add(
            110,
            poll,
            (self as *const Ui).cast_mut().cast(),
        ));
        self.draw();
    }
    unsafe fn handle(&self, a: Action) {
        match a {
            Action::Page(n) => {
                {
                    let mut data = self.state.borrow_mut();
                    data.page = n;
                    data.offset = 0;
                }
                gtk_entry_set_text(self.entry, s("").as_ptr());
                self.draw();
            }
            Action::Offset(n) => {
                self.state.borrow_mut().offset = n;
                self.draw();
            }
            Action::Refresh => self.start("Читаем список приложений…", || Reply::Local(local())),
            Action::Fetch => self.start("Загружаем каталог Flathub…", || {
                Reply::Catalogue(catalogue())
            }),
            Action::Check => self.start(
                "Проверяем GitHub и источники Flatpak…",
                || Reply::Updates(check()),
            ),
            Action::Package(op, id) => {
                if !id.is_empty() && !valid_id(&id) {
                    return;
                }
                self.start(
                    "Подтвердите действие в окне терминала…",
                    move || {
                        let result = Command::new("xfce4-terminal")
                            .args([
                                "--disable-server",
                                "--title=Магазин приложений",
                                "--execute",
                                "timor-package",
                                op,
                                &id,
                            ])
                            .status();
                        Reply::Finished(result.is_ok())
                    },
                );
            }
            Action::Link(link) => self.handle(Action::Launch(vec!["xdg-open".into(), link])),
            Action::Launch(args) => {
                if let Ok(mut child) = Command::new(&args[0]).args(&args[1..]).spawn() {
                    std::thread::spawn(move || {
                        let _ = child.wait();
                    });
                } else {
                    gtk_label_set_text(self.status, s("Не удалось открыть приложение.").as_ptr());
                }
            }
        }
    }
    unsafe fn bind(&self, b: Widget, a: Action) {
        let data = Box::into_raw(Box::new(Binding {
            ui: self,
            action: a,
        }));
        g_signal_connect_data(
            b,
            s("clicked").as_ptr(),
            click,
            data.cast(),
            Some(free_binding),
            0,
        );
    }
    unsafe fn button(&self, parent: Widget, caption: &str, action: Action, on: bool) -> Widget {
        let b = gtk_button_new_with_label(s(caption).as_ptr());
        gtk_widget_set_name(b, s(if on { "pill-on" } else { "pill" }).as_ptr());
        let mutates = matches!(
            action,
            Action::Package(..) | Action::Fetch | Action::Check | Action::Refresh
        );
        if mutates && self.timer.get() != 0 {
            gtk_widget_set_sensitive(b, 0);
        }
        self.bind(b, action);
        add(parent, b, false);
        b
    }
    unsafe fn row(&self, icon: &str, title: &str, description: &str) -> Widget {
        let r = gtk_box_new(0, 12);
        gtk_widget_set_name(r, s("store-row").as_ptr());
        add(self.list, r, false);
        image(r, icon, 38);
        let lines = gtk_box_new(1, 4);
        add(r, lines, true);
        text(lines, title, "title");
        text(lines, description, "description");
        r
    }
    unsafe fn heading(&self, name: &str) {
        text(self.list, name, "store-section");
    }
    unsafe fn apps(&self, apps: &Apps, local: &Local, q: &str, page: usize, offset: usize) {
        let filtered = search(apps, q);
        let count = filtered.len();
        if count == 0 {
            self.heading(if !q.is_empty() {
                "По запросу ничего не найдено"
            } else if page == 3 {
                "Нет новых версий приложений"
            } else {
                "Здесь появятся приложения Flatpak"
            });
            return;
        }
        let start = if offset < count { offset } else { 0 };
        let end = (start + PAGE).min(count);
        let pager = gtk_box_new(0, 8);
        add(self.list, pager, false);
        text(
            pager,
            &format!("{}–{} из {}", start + 1, end, count),
            "tiny",
        );
        add(pager, gtk_box_new(0, 0), true);
        if start > 0 {
            self.button(
                pager,
                "Назад",
                Action::Offset(start.saturating_sub(PAGE)),
                false,
            );
        }
        if end < count {
            self.button(pager, "Далее", Action::Offset(end), false);
        }
        for (id, app) in &filtered[start..end] {
            let mut detail = (*id).to_owned();
            if !app.version.is_empty() {
                detail.push_str(&format!("  ·  {}", app.version));
            }
            if !app.detail.is_empty() {
                detail.push_str(&format!("  ·  {}", app.detail));
            }
            let installed = local.installed.contains_key(*id);
            let row = self.row(
                if installed {
                    id.as_str()
                } else {
                    "application-x-executable"
                },
                &app.name,
                &detail,
            );
            if page == 3 {
                self.button(
                    row,
                    "Обновить",
                    Action::Package("update", id.to_string()),
                    true,
                );
            } else if installed {
                self.button(
                    row,
                    "Открыть",
                    launch(&["flatpak", "run", "--user", id]),
                    false,
                );
                if page == 2 {
                    self.button(
                        row,
                        "Удалить",
                        Action::Package("remove", id.to_string()),
                        false,
                    );
                }
            } else if local.source == Source::Ready {
                self.button(
                    row,
                    "Установить",
                    Action::Package("install", id.to_string()),
                    true,
                );
            }
        }
    }
    unsafe fn draw(&self) {
        let d = self.state.borrow();
        gtk_container_foreach(self.list, clear_item, null_mut());
        gtk_label_set_text(self.title, s(PAGES_STORE[d.page].0).as_ptr());
        for (i, t) in self.tabs.borrow().iter().enumerate() {
            gtk_widget_set_name(
                *t,
                s(if i == d.page { "selected" } else { "choice" }).as_ptr(),
            );
        }
        let q = query(self.entry);
        gtk_widget_set_visible(self.entry, (d.page != 3) as i32);
        let message = if d.status.is_empty() {
            "Установка и обновление приложений требуют подтверждения."
        } else {
            &d.status
        };
        gtk_label_set_text(self.status, s(message).as_ptr());
        let Some(l) = d.local.as_ref() else { return };
        gtk_label_set_text(self.space, s(&format!("Свободно  ·  {}", l.free)).as_ptr());
        if d.page == 0 {
            let banner = gtk_box_new(0, 16);
            gtk_widget_set_name(banner, s("store-hero").as_ptr());
            add(self.list, banner, false);
            image(banner, "timor-store", 64);
            let info = gtk_box_new(1, 5);
            add(banner, info, true);
            text(info, "Магазин приложений", "store-title");
            text(
                info,
                if l.persistent {
                    "Приложения в домашней папке"
                } else {
                    "Live  ·  Изменения исчезнут после перезагрузки"
                },
                "description",
            );
            self.button(banner, "Каталог", Action::Page(1), true);
            self.heading("В составе системы");
            let mut hits = 0;
            for &(name, detail, icon, cmd) in BUILTIN {
                let key = normalized(&format!("{} {} {}", name, detail, cmd[0]));
                if !normalized(&q).split_whitespace().all(|w| key.contains(w)) {
                    continue;
                }
                let row = self.row(icon, name, detail);
                self.button(row, "Открыть", launch(cmd), false);
                hits += 1;
            }
            if hits == 0 {
                self.heading("Нет совпадений. Попробуйте поиск в каталоге.");
            }
        } else if d.page == 1 {
            match l.source {
                Source::Missing => {
                    let row = self.row(
                        "system-software-install",
                        "Flathub",
                        "Добавить источник только для вашего пользователя",
                    );
                    self.button(
                        row,
                        "Подключить",
                        Action::Package("connect", String::new()),
                        true,
                    );
                    self.heading("После подключения нажмите «Загрузить».");
                }
                Source::Other => self.heading("Имя Flathub уже занято другим источником."),
                Source::Unavailable => {
                    self.heading("Flatpak недоступен. Попробуйте обновить список.")
                }
                Source::Ready => {
                    let row = self.row(
                        "system-software-install",
                        "Flathub",
                        "Поиск по названию, описанию или идентификатору",
                    );
                    self.button(
                        row,
                        if d.catalogue.is_some() {
                            "Обновить"
                        } else {
                            "Загрузить"
                        },
                        Action::Fetch,
                        true,
                    );
                    if let Some(apps) = &d.catalogue {
                        self.apps(apps, l, &q, 1, d.offset);
                    }
                }
            }
        } else if d.page == 2 {
            self.heading("Приложения Flatpak текущего пользователя");
            self.apps(&l.installed, l, &q, 2, d.offset);
        } else {
            let current = format!("Timor OS Live  {}", VERSION);
            let row = self.row(
                "computer",
                &current,
                "Проверенные сборки из основной ветки GitHub",
            );
            self.button(row, "Проверить", Action::Check, true);
            if let Some(updates) = &d.updates {
                if let Some(release) = &updates.system {
                    let row = self.row(
                        "media-optical",
                        &release.message,
                        "Сохраните предыдущий образ перед заменой.",
                    );
                    self.button(
                        row,
                        if release.available {
                            "Скачать ISO"
                        } else {
                            "Сборка"
                        },
                        Action::Link(release.link.clone()),
                        false,
                    );
                } else {
                    self.heading("GitHub недоступен. Попробуйте позже.");
                }
            }
            let row = self.row(
                "system-software-update",
                "Приложения и компоненты",
                "Обновления Flatpak в домашней папке",
            );
            self.button(
                row,
                "Обновить все",
                Action::Package("all", String::new()),
                false,
            );
            if let Some(updates) = &d.updates {
                if let Some(apps) = &updates.apps {
                    self.apps(apps, l, "", 3, d.offset);
                } else {
                    self.heading("Не удалось проверить источники Flatpak.");
                }
            }
        }
        gtk_widget_show_all(self.list);
        gtk_adjustment_set_value(gtk_scrolled_window_get_vadjustment(self.scroll), 0.);
    }
}
pub unsafe fn run(updates: bool) {
    if gtk_init_check(null_mut(), null_mut()) == 0 {
        return;
    }
    load_css();
    let win = gtk_window_new(0);
    gtk_window_set_title(win, s("Магазин приложений").as_ptr());
    gtk_window_set_icon_name(win, s("timor-store").as_ptr());
    gtk_window_set_position(win, 1);
    gtk_window_set_default_size(
        win,
        896,
        (gdk_screen_get_height(gdk_screen_get_default()) - 154).clamp(420, 662),
    );
    let header = settings::header(win, gtk_box_new(0, 0), 202);
    let title = text(header, "Обзор", "top-title");
    gtk_widget_set_size_request(title, 150, -1);
    add(header, gtk_box_new(0, 0), true);
    let entry = gtk_search_entry_new();
    gtk_entry_set_placeholder_text(entry, s("Поиск приложений").as_ptr());
    add(header, entry, false);
    let root = gtk_box_new(0, 0);
    gtk_container_add(win, root);
    let side = gtk_box_new(1, 6);
    gtk_widget_set_size_request(side, 202, -1);
    gtk_widget_set_name(side, s("sidebar").as_ptr());
    add(root, side, false);
    let page = gtk_box_new(1, 8);
    gtk_widget_set_name(page, s("page").as_ptr());
    gtk_container_set_border_width(page, 18);
    add(root, page, true);
    let list = gtk_box_new(1, 7);
    let scroll = settings::scroll(list);
    add(page, scroll, true);
    let status = text(page, "", "tiny");
    let space = gtk_label_new(s("").as_ptr());
    let ui = Box::new(Ui {
        list,
        scroll,
        entry,
        title,
        status,
        space,
        tabs: RefCell::new(Vec::new()),
        timer: Cell::new(0),
        state: RefCell::new(Data {
            page: if updates { 3 } else { 0 },
            offset: 0,
            local: None,
            catalogue: None,
            updates: None,
            status: String::new(),
            pending: None,
        }),
    });
    let group = gtk_accel_group_new();
    gtk_window_add_accel_group(win, group);
    for (i, (name, icon)) in PAGES_STORE.iter().enumerate() {
        let b = gtk_button_new();
        let line = gtk_box_new(0, 11);
        gtk_container_add(b, line);
        image(line, icon, 18);
        label(line, name, "nav-title");
        ui.bind(b, Action::Page(i));
        gtk_widget_add_accelerator(b, s("clicked").as_ptr(), group, 49 + i as u32, 4, 0);
        ui.tabs.borrow_mut().push(b);
        add(side, b, false);
    }
    add(side, gtk_box_new(0, 0), true);
    gtk_widget_set_name(space, s("tiny").as_ptr());
    add(side, space, false);
    let refresh = ui.button(side, "Обновить список", Action::Refresh, false);
    gtk_widget_add_accelerator(refresh, s("clicked").as_ptr(), group, 0xffc2, 0, 0);
    g_object_unref(group);
    ui.button(side, "Программы Debian", launch(&["gnome-software"]), false);
    ui.button(side, "Сборки GitHub", Action::Link(RUNS.into()), false);
    g_signal_connect_data(
        entry,
        s("changed").as_ptr(),
        typed,
        (&*ui as *const Ui).cast_mut().cast(),
        None,
        0,
    );
    g_signal_connect_data(win, s("destroy").as_ptr(), close, null_mut(), None, 0);
    gtk_widget_show_all(win);
    if !updates {
        gtk_widget_grab_focus(entry);
    }
    ui.start("Читаем список приложений…", || {
        Reply::Local(local())
    });
    gtk_main();
    if ui.timer.get() != 0 {
        g_source_remove(ui.timer.get());
    }
}
