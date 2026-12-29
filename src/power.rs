//! Session actions require a second, explicit choice.
use super::*;
#[cfg_attr(target_os = "linux", link(name = "gtk-3"))]
extern "C" {
    fn gtk_init_check(a: Widget, b: Widget) -> i32;
    fn gtk_window_new(t: i32) -> Widget;
    fn gtk_button_new_with_label(t: Str) -> Widget;
    fn gtk_window_set_resizable(w: Widget, on: i32);
    fn gtk_main();
    fn gtk_main_quit();
    fn gtk_label_set_text(w: Widget, t: Str);
    fn gtk_button_set_label(w: Widget, t: Str);
}
const ACTIONS: [(&str, &str); 3] = [
    ("Выйти", "--logout"),
    ("Перезапустить", "--reboot"),
    ("Выключить", "--halt"),
];
struct Power {
    label: Widget,
    ok: Widget,
    stack: Widget,
    choice: usize,
}
unsafe extern "C" fn quit(_: Widget, _: Widget) {
    gtk_main_quit()
}
unsafe extern "C" fn action(b: Widget, data: Widget) {
    let (state, id) = *data.cast::<(*mut Power, usize)>();
    let ui = &mut *state;
    match id {
        0..=2 => {
            ui.choice = id;
            let title = ACTIONS[id].0;
            gtk_label_set_text(ui.label, s(&format!("{title}?")).as_ptr());
            gtk_button_set_label(ui.ok, s(title).as_ptr());
            settings::gtk_stack_set_visible_child_name(ui.stack, s("confirm").as_ptr());
        }
        3 => {
            settings::gtk_stack_set_visible_child_name(ui.stack, s("actions").as_ptr());
        }
        _ => {
            let cmd = ACTIONS[ui.choice].1;
            gtk_widget_set_visible(b, 0);
            if Command::new("xfce4-session-logout")
                .arg(cmd)
                .spawn()
                .is_err()
            {
                gtk_label_set_text(ui.label, s("Действие недоступно").as_ptr());
                gtk_widget_set_visible(b, 1);
            } else {
                gtk_main_quit()
            }
        }
    }
}
unsafe extern "C" fn release(data: Widget, _: Widget) {
    drop(Box::from_raw(data.cast::<(*mut Power, usize)>()))
}
unsafe fn button(r: Widget, ui: *mut Power, n: usize, t: &str) -> Widget {
    let b = gtk_button_new_with_label(s(t).as_ptr());
    gtk_widget_set_name(b, s(if n == 4 { "pill-on" } else { "pill" }).as_ptr());
    add(r, b, true);
    g_signal_connect_data(
        b,
        s("clicked").as_ptr(),
        action,
        Box::into_raw(Box::new((ui, n))).cast(),
        Some(release),
        0,
    );
    b
}
pub unsafe fn run() {
    if gtk_init_check(null_mut(), null_mut()) == 0 {
        return;
    }
    load_css();
    let win = gtk_window_new(0);
    gtk_window_set_position(win, 1);
    gtk_window_set_resizable(win, 0);
    gtk_window_set_title(win, s("Завершение работы").as_ptr());
    gtk_window_set_icon_name(win, s("system-shutdown").as_ptr());
    let stack = gtk_stack_new();
    gtk_container_add(win, stack);
    gtk_container_set_border_width(stack, 20);
    let l = gtk_label_new(s("").as_ptr());
    gtk_widget_set_name(l, s("top-title").as_ptr());
    let mut state = Box::new(Power {
        label: l,
        ok: null_mut(),
        stack,
        choice: 0,
    });
    for k in ["actions", "confirm"] {
        let page = gtk_box_new(1, 16);
        gtk_stack_add_titled(stack, page, s(k).as_ptr(), s(k).as_ptr());
        let r = gtk_box_new(0, 8);
        if k == "actions" {
            label(page, "Завершение работы", "top-title");
            label(
                page,
                "Сохраните изменения в открытых приложениях.",
                "description",
            );
            for (n, (t, _)) in ACTIONS.iter().enumerate() {
                button(r, &mut *state, n, t);
            }
        } else {
            add(page, l, false);
            label(
                page,
                "Данные временного сеанса могут быть потеряны.",
                "description",
            );
            button(r, &mut *state, 3, "Отмена");
            state.ok = button(r, &mut *state, 4, "Подтвердить");
        }
        add(page, r, false)
    }
    g_signal_connect_data(win, s("destroy").as_ptr(), quit, null_mut(), None, 0);
    gtk_widget_show_all(win);
    gtk_main();
}
