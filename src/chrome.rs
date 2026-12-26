use super::*;
use Act::*;
const W: u32 = 0xfafaff;
const MENU: [(&str, i32); 5] = [
    ("Timor", 84),
    ("Файл", 56),
    ("Вид", 48),
    ("Переход", 82),
    ("Окно", 60),
];
#[derive(Default)]
pub struct Shell {
    pub month: i32,
    pub files: files::Browser,
    pub top: usize,
    pub menu: Option<usize>,
    pub offset: [Option<(i32, i32)>; 2],
    pub large: [bool; 2],
    pub minimized: [bool; 2],
    pub moving: Option<(usize, i32, i32)>,
}
pub fn geometry((w, h): (i32, i32), pos: Option<(i32, i32)>, large: bool, i: usize) -> (R, f32) {
    let fit = ((w - 24) as f32 / 812.)
        .min((h - 144) as f32 / 562.)
        .max(0.1);
    let scale = if large { fit } else { fit.min(1.) };
    let (a, b) = ((812. * scale).round() as i32, (562. * scale).round() as i32);
    let (cx, cy) = ((w - a) / 2, (h - b) / 2);
    let (x, y) = if large {
        (cx, 42)
    } else {
        pos.unwrap_or((cx + 85 * i as i32, cy - 30 * i as i32))
    };
    (
        [
            x.clamp(6, (w - a - 6).max(6)),
            y.clamp(40, (h - b - 95).max(40)),
            a,
            b,
        ],
        scale,
    )
}
impl Desk {
    pub fn window_rect(&self, i: usize) -> (R, f32) {
        geometry(self.size(), self.shell.offset[i], self.shell.large[i], i)
    }
    pub fn visible(&self, i: usize) -> bool {
        if i == 0 {
            self.open
        } else {
            self.shell.files.open
        }
    }
    pub fn front(&self) -> Option<usize> {
        [self.shell.top, 1 - self.shell.top]
            .into_iter()
            .find(|&i| self.visible(i))
    }
    pub fn close_window(&mut self, i: usize, mini: bool) {
        if i == 0 {
            self.open = false;
        } else {
            self.shell.files.open = false;
        }
        self.shell.minimized[i] = mini;
        if !mini {
            self.shell.large[i] = false;
            self.shell.offset[i] = None;
        }
        self.shell.top = 1 - i;
    }
    pub fn window_at(&self, x: i32, y: i32) -> Option<usize> {
        [self.shell.top, 1 - self.shell.top]
            .into_iter()
            .find(|&i| self.visible(i) && contains(self.window_rect(i).0, x, y))
    }
    pub fn window(&mut self, i: usize) {
        let ([left, top, ..], factor) = self.window_rect(i);
        let x = (left as f32 / factor).round() as i32;
        let y = (top as f32 / factor).round() as i32;
        let start = self.hits.len();
        let base = self.s.scale;
        self.s.scale *= factor;
        let active = self.front() == Some(i);
        let r = [x, y, 812, 562];
        self.shadow(r, 17);
        self.material(r, 17, 0x1b1b23, 0.205);
        self.s.rect([x + 198, y + 1, 613, 560], 0x242429, 16);
        self.s.rect([x + 198, y + 1, 26, 560], 0x242429, 0);
        self.s.rect([x + 197, y + 1, 1, 560], 0x14141b, 0);
        self.s.rect([x + 198, y + 55, 613, 1], 0x414147, 0);
        self.hits.push((r, Noop));
        self.hits.push(([x, y, 812, 55], Act::MoveWindow(i)));
        let lights = [CloseWin(i), MiniWin(i), ZoomWin(i)];
        let hovered = self.hover.is_some_and(|a| lights.contains(&a));
        for (k, a) in lights.into_iter().enumerate() {
            let l = x + 15 + k as i32 * 21;
            self.s.rect(
                [l, y + 21, 13, 13],
                if active || hovered {
                    [0xff6059, 0xffbd44, 0x28c840][k]
                } else {
                    0x848390
                },
                7,
            );
            self.hits.push(([l - 3, y + 17, 19, 21], a));
            if hovered {
                self.s
                    .label([l - 1, y + 18, 15, 17], ["×", "−", "+"][k], 12, 0x462e28);
            }
        }
        if i == 0 {
            self.settings(x, y);
        } else {
            self.files_body(x, y);
        }
        self.s.scale = base;
        for (r, _) in &mut self.hits[start..] {
            *r = r.map(|v| (v as f32 * factor).round() as i32);
        }
    }
    pub fn top(&mut self, w: i32, clock: &str, date: &str, c: u32) {
        self.material([0, 0, w, 33], 0, 0x16132a, 0.46);
        let mut x = 9;
        tray::logo(&mut self.s, 16, 6, 21);
        for (k, (label, width)) in MENU.iter().enumerate() {
            let r = [x, 2, *width, 29];
            self.hits.push((r, Menu(k)));
            if self.shell.menu == Some(k) || self.hover == Some(Menu(k)) {
                self.s.rect(r, 0x645882, 7);
                if k == 0 {
                    tray::logo(&mut self.s, 16, 6, 21);
                }
            }
            let skip = if k == 0 { 32 } else { 0 };
            self.s
                .text([x + skip, 1, width - skip, 30], label, 14, W, true, k == 0);
            x += width;
        }
        let title = if self.deadline.is_some() {
            format!("{:02}:{:02}", self.remaining / 60, self.remaining % 60)
        } else if self.track.name.is_empty() {
            "Музыка".into()
        } else {
            self.track.name.clone()
        };
        self.s.rect([w / 2 - 98, -11, 196, 42], 0x0b0913, 15);
        self.cover([w / 2 - 83, 5, 21, 21], c);
        self.s
            .text([w / 2 - 55, 1, 111, 28], &title, 12, W, true, true);
        for j in 0..5 {
            let n = [5, 10, 15, 8, 4][j];
            self.s
                .rect([w / 2 + 64 + j as i32 * 4, 16 - n / 2, 2, n], c, 1);
        }
        self.hits.push(([w / 2 - 98, 0, 196, 32], Island));
        let layout = unsafe {
            GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), null_mut())) as usize
                & 0x3ff
        };
        self.s.label(
            [w - 376, 1, 42, 30],
            match layout {
                25 => "РУС",
                9 => "ENG",
                34 => "УКР",
                7 => "DE",
                _ => "Язык",
            },
            11,
            W,
        );
        if self.battery <= 100 {
            self.s
                .label([w - 333, 1, 45, 30], &format!("{}%", self.battery), 12, W);
            self.s.rect([w - 287, 10, 23, 12], W, 3);
            self.s.rect([w - 286, 11, 21, 10], 0x313343, 2);
            self.s.rect(
                [w - 285, 12, 19 * self.battery as i32 / 100, 8],
                if self.ac { 0x8befaf } else { W },
                2,
            );
            self.s.rect([w - 263, 14, 2, 4], W, 1);
        } else {
            self.s.glyph([w - 303, 0, 32, 32], '\u{e945}', 16, W);
        }
        self.icon_button([w - 251, 2, 30, 29], '\u{e721}', Apps);
        let a = Menu(5);
        let r = [w - 219, 2, 36, 29];
        self.hits.push((r, a));
        if self.hover == Some(a) || self.shell.menu == Some(5) {
            self.s.rect(r, 0x645882, 7);
        }
        for k in 0..2 {
            self.s.rect([r[0] + 9, 9 + k * 9, 19, 6], W, 3);
            self.s
                .rect([r[0] + 10 + k * 11, 10 + k * 9, 5, 4], 0x26263b, 2);
        }
        self.link(
            [w - 182, 2, 170, 29],
            &format!("{date}   {clock}"),
            Menu(6),
            13,
            W,
        );
    }
    pub fn popup(&mut self, w: i32) {
        let Some(k) = self.shell.menu else {
            return;
        };
        self.hits.push(([0, 34, w, self.size().1 - 34], Dismiss));
        if k == 5 {
            return self.controls(w);
        }
        if k == 6 {
            return self.calendar(w);
        }
        let front = self.front();
        let mut items = match k {
            0 => vec![
                ("Настройки Timor…", "Ctrl + ,", Tab(0)),
                ("Обновления…", "", Tab(8)),
                ("Параметры Windows", "", App(4)),
                ("Свернуть Timor", "", Minimize),
                ("Выйти из Timor", "Alt + F4", Quit),
            ],
            1 => vec![
                ("Файлы", "Ctrl + N", Files),
                ("Открыть в Проводнике", "", App(0)),
                ("Моя заметка", "", Note),
                ("Калькулятор", "", App(3)),
            ],
            2 => vec![
                ("Фон «Призма»", "", Prism),
                ("Профили", "", Tab(0)),
                ("Обои", "", Tab(1)),
                ("Оформление", "", Tab(2)),
                ("Виджеты", "", Tab(3)),
                ("Настроить Dock…", "", Tab(4)),
                ("Часы", "", Clock),
            ],
            3 => vec![
                ("Приложения", "Ctrl + пробел", Apps),
                ("Домой", "", Folder(0)),
                ("Рабочий стол", "", Folder(1)),
                ("Загрузки", "", Folder(2)),
                ("Документы", "", Folder(3)),
                ("Изображения", "", Folder(4)),
                ("Музыка", "", Folder(5)),
            ],
            4 => vec![
                ("Файлы", "", Files),
                ("Настройки", "", Tab(self.tab)),
                ("Свернуть Timor", "", Minimize),
            ],
            _ => return,
        };
        if let (4, Some(i)) = (k, front) {
            items.push(("Свернуть окно", "Ctrl + M", MiniWin(i)));
            items.push((
                if self.shell.large[i] {
                    "Обычный размер"
                } else {
                    "Увеличить окно"
                },
                "",
                ZoomWin(i),
            ));
            items.push(("Закрыть окно", "Ctrl + W", CloseWin(i)));
        }
        let x = 9 + MENU.iter().take(k).map(|p| p.1).sum::<i32>();
        let r = [x, 35, 286, 16 + items.len() as i32 * 33];

        self.shadow(r, 14);
        self.material(r, 14, 0x1f1f29, 0.16);
        for (i, (label, hint, a)) in items.into_iter().enumerate() {
            let y = 43 + i as i32 * 33;
            let r = [x + 6, y, 274, 32];
            self.hits.push((r, a));
            let sel = self.hover == Some(a);
            if sel {
                self.s.rect(r, 0x1678ec, 8);
            }
            self.s
                .text([x + 17, y, 242, 31], label, 14, W, false, false);
            self.s.text(
                [x + 172, y, 103, 31],
                hint,
                12,
                if sel { W } else { 0xb8b6c4 },
                true,
                false,
            );
        }
    }
}
