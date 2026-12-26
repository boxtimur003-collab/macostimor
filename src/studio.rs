use super::*;
use Act::*;
pub const PRESETS: [[i8; 10]; 8] = [
    [0; 10],
    [6, 5, 4, 2, 1, 0, 0, 0, 0, 0],
    [-1, -1, 0, 0, 0, 0, 1, 3, 5, 6],
    [-4, -3, -1, 1, 3, 4, 3, 1, 0, 0],
    [0, 2, 3, 1, -1, -1, 1, 3, 3, 1],
    [4, 3, 1, -1, -2, 0, 2, 3, 4, 4],
    [3, 2, 1, 2, -1, -1, 1, 2, 3, 3],
    [3, 2, 1, 0, -1, 0, 1, 2, 3, 2],
];
const TITLES: [&str; 5] = ["Орбита", "Северное сияние", "Аркада", "Прилив", "Горизонт"];
const TABS: [&str; 9] = [
    "Профили",
    "Обои",
    "Оформление",
    "Виджеты",
    "Нижняя панель",
    "Плеер",
    "Эквалайзер",
    "Система",
    "Обновления",
];
const W: u32 = 0xf5f5f8;
const D: u32 = 0xa9abb8;
impl Desk {
    fn row(&mut self, x: i32, y: i32, label: &str, subtitle: &str, on: bool, a: Act) {
        self.s.rect(
            [x, y, 556, 63],
            if self.hover == Some(a) {
                0x2d303c
            } else {
                0x22232c
            },
            11,
        );
        self.s
            .text([x + 17, y + 8, 430, 23], label, 15, W, false, true);
        self.s
            .text([x + 17, y + 32, 458, 22], subtitle, 12, D, false, false);
        self.s.rect(
            [x + 493, y + 19, 46, 25],
            if on {
                THEMES[self.profile().color]
            } else {
                0x41444d
            },
            13,
        );
        self.s
            .rect([x + 496 + if on { 21 } else { 0 }, y + 22, 19, 19], W, 10);
        self.hits.push(([x, y, 556, 63], a));
    }
    fn title(&mut self, x: i32, y: i32, label: &str) {
        self.s.text([x, y, 550, 26], label, 16, W, false, true);
    }
    fn sub(&mut self, x: i32, y: i32, label: &str) {
        self.s.text([x, y, 555, 25], label, 13, D, false, false);
    }
    fn thumbs(&mut self) {
        if !self.thumbs.is_empty() {
            return;
        }
        for i in 0..5 {
            let p = crate::Profile::new(i);
            let mut s = unsafe { Surface::new(340, 190) };
            let v = if i == 0 {
                vec![0x030304; 340 * 190]
            } else {
                art::sky(i, 340, 190)
            };
            s.data().copy_from_slice(&v);
            s.scale = 0.25;
            s.scene(p.scene, THEMES[p.color], 0.7, 0.);
            s.rect([16, 8, 183, 25], 0x12141a, 11);
            s.rect([574, -10, 201, 37], 0x0b0c11, 10);
            for j in 0..6 {
                if p.cards[j][2] == 0 {
                    continue;
                }
                let (w, h) = DIMS[j];
                let x = if p.cards[j][0] < 0 {
                    1360 - w - 24
                } else {
                    p.cards[j][0]
                };
                let y = p.cards[j][1];
                s.card([x, y, w, h]);
                s.rect([x + 16, y + 17, w / 2, 11], 0x747682, 6);
                s.rect([x + 16, y + h - 30, w - 32, 8], THEMES[p.color], 4);
            }
            s.rect([437, 693, 486, 58], 0x13151c, 12);
            for k in 0..11 {
                s.rect([446 + k * 43, 703, 35, 35], THEMES[(k + 3) as usize], 8);
            }
            unsafe {
                GdiFlush();
            }
            self.thumbs.push(s.data().to_vec());
        }
    }
    pub fn move_eq(&mut self, i: usize, y: i32) {
        let top = (self.size().1 - 562) / 2 + 184;
        let g = (((top + 71 - y) as f32 / 71.) * 9.).round().clamp(-9., 9.) as i8;
        if self.c.gains[i] != g {
            self.c.gains[i] = g;
            if let Some(p) = &self.player {
                let _ = p.adjust(self.c.gains);
            }
        }
    }
    pub fn settings(&mut self, w: i32) {
        let h = self.size().1;
        let left = (w - 812) / 2;
        let y = (h - 562) / 2;
        let c = THEMES[self.profile().color];
        let x = left + 227;
        self.s.rect([left - 3, y - 3, 818, 568], 0x0a0a0f, 22);
        self.s.rect([left, y, 812, 562], 0x454650, 19);
        self.s.rect([left + 1, y + 1, 810, 560], 0x15161e, 18);
        self.s.rect([left + 1, y + 1, 195, 560], 0x1e202b, 18);
        self.s.rect([left + 174, y + 1, 23, 560], 0x1e202b, 0);
        self.s.rect([left + 197, y + 1, 1, 560], 0x343542, 0);
        self.hits.push(([left, y, 812, 562], Noop));
        tray::logo(&mut self.s, left + 18, y + 15, 37);
        self.s
            .text([left + 63, y + 16, 118, 32], "Timor", 23, W, false, true);
        self.s.text(
            [left + 22, y + 62, 146, 23],
            "РАБОЧИЙ СТОЛ",
            10,
            D,
            false,
            true,
        );
        self.link([left + 767, y + 14, 31, 31], "×", Settings, 20, D);
        for (i, label) in TABS.iter().enumerate() {
            let top = y + 94 + i as i32 * 38 + if i >= 5 { 34 } else { 0 };
            let active = self.tab as usize == i;
            let a = Tab(i as u8);
            if active || self.hover == Some(a) {
                self.s.rect(
                    [left + 11, top, 174, 36],
                    if active {
                        mix(0x2b2c37, c, 0.12)
                    } else {
                        0x292c37
                    },
                    8,
                );
            }
            if active {
                self.s.rect([left + 12, top + 9, 3, 18], c, 2);
            }
            self.s.label(
                [left + 21, top, 26, 36],
                ["◫", "▧", "◐", "⊞", "▤", "♫", "≋", "⚙", "↓"][i],
                17,
                if active { c } else { D },
            );
            self.s.text(
                [left + 55, top, 136, 36],
                label,
                14,
                if active { W } else { 0xc2c5d0 },
                false,
                active,
            );
            self.hits.push(([left + 11, top, 174, 36], a));
        }
        self.s.text(
            [left + 22, y + 287, 155, 20],
            "МУЗЫКА И СИСТЕМА",
            10,
            D,
            false,
            true,
        );
        self.s.rect([left + 17, y + 478, 161, 1], 0x3c3d47, 0);
        self.link([left + 16, y + 495, 158, 37], "Выйти из Timor", Quit, 13, D);
        self.s.text(
            [x, y + 21, 455, 39],
            TABS[self.tab as usize],
            26,
            W,
            false,
            true,
        );
        match self.tab {
            0 => {
                self.thumbs();
                let i = self.c.current;
                self.s
                    .bitmap([x, y + 81, 322, 180], &self.thumbs[i], 340, 190);
                self.s
                    .text([x + 343, y + 88, 209, 38], TITLES[i], 20, W, false, true);
                self.s.text(
                    [x + 344, y + 128, 205, 20],
                    "Текущий профиль",
                    13,
                    D,
                    false,
                    false,
                );
                self.btn(
                    [x + 343, y + 166, 208, 34],
                    "Настроить оформление",
                    Tab(2),
                    true,
                );
                self.btn(
                    [x + 343, y + 211, 208, 34],
                    "Сбросить профиль",
                    Reset,
                    false,
                );
                self.title(x, y + 286, "Выберите рабочий стол");
                for j in 0..5 {
                    let a = x + (j % 3) as i32 * 187;
                    let b = y + 326 + (j / 3) as i32 * 115;
                    if j == i || self.hover == Some(Act::Profile(j)) {
                        self.s.rect(
                            [a - 3, b - 3, 178, 88],
                            if j == i { c } else { 0x686b78 },
                            7,
                        );
                    }
                    self.s.bitmap([a, b, 172, 82], &self.thumbs[j], 340, 190);
                    self.s.text(
                        [a, b + 83, 169, 24],
                        TITLES[j],
                        13,
                        if j == i { c } else { W },
                        false,
                        true,
                    );
                    self.hits.push(([a, b, 172, 104], Act::Profile(j)));
                }
            }
            1 => {
                self.sub(
                    x,
                    y + 64,
                    "Выберите сцену или добавьте свой фон. Правой кнопкой можно убрать файл.",
                );
                for i in 0..12 {
                    let a = x + (i % 3) as i32 * 187;
                    let b = y + 105 + (i / 3) as i32 * 89;
                    let active = self.profile().scene == i;
                    self.s.rect(
                        [a, b, 176, 77],
                        if active {
                            mix(0x22232c, c, 0.22)
                        } else if self.hover == Some(Scene(i)) {
                            0x333643
                        } else {
                            0x22232c
                        },
                        10,
                    );
                    unsafe {
                        GdiFlush();
                    }
                    let z = self.s.scale;
                    for k in 0..45 {
                        let t = k as f32 / 45. * std::f32::consts::TAU;
                        let rr = 12. + 4. * (t * ((i % 5 + 1) as f32)).cos();
                        let (u, v) = if i == 11 {
                            (t * 9. - 27., 0.)
                        } else if i % 2 == 1 {
                            (t * 14. - 43., (t * (1. + i as f32 * 0.25)).sin() * 10.)
                        } else {
                            (rr * t.cos() * 1.5, rr * t.sin())
                        };
                        self.s.dot(
                            (a as f32 + 88. + u) * z,
                            (b as f32 + 25. + v) * z,
                            z * 1.6,
                            if active { c } else { 0xaeb4c9 },
                        );
                    }
                    self.s.label([a, b + 45, 176, 25], SCENES[i], 13, W);
                    self.hits.push(([a, b, 176, 77], Scene(i)));
                }
                self.btn(
                    [x, y + 474, 256, 39],
                    "Выбрать фото или видео",
                    Wall,
                    !self.profile().wall.is_empty(),
                );
                self.btn(
                    [x + 276, y + 474, 274, 39],
                    &format!("Частота кадров    {} кадр/с", self.c.fps),
                    Fps,
                    false,
                );
            }
            2 => {
                self.title(x, y + 80, "Цвет акцента");
                for (i, tint) in THEMES.iter().enumerate() {
                    let a = x + (i % 10) as i32 * 54;
                    let b = y + 125 + (i / 10) as i32 * 49;
                    if *tint == c {
                        self.s.rect([a - 3, b - 3, 39, 39], W, 20);
                        self.s.rect([a - 1, b - 1, 35, 35], 0x171820, 18);
                    }
                    self.s.rect([a, b, 33, 33], *tint, 17);
                    self.hits.push(([a, b, 34, 34], Color(i)));
                }
                self.title(x, y + 236, "Материал виджетов");
                for (i, t) in ["Стекло", "Сплошной"].iter().enumerate() {
                    self.btn(
                        [x + i as i32 * 184, y + 272, 176, 33],
                        t,
                        if self.c.solid == (i == 1) {
                            Noop
                        } else {
                            Solid
                        },
                        self.c.solid == (i == 1),
                    );
                }
                self.title(x, y + 327, "Плотность стекла на фото");
                for (i, t) in ["40 %", "58 %", "74 %", "90 %"].iter().enumerate() {
                    self.btn(
                        [x + i as i32 * 138, y + 364, 130, 33],
                        t,
                        Dim(i as u8),
                        self.c.dim == i as u8,
                    );
                }
                self.title(x, y + 419, "Цвет звуковой волны");
                for (i, t) in ["По теме", "Градиент", "Белый"].iter().enumerate()
                {
                    self.btn(
                        [x + i as i32 * 184, y + 459, 176, 33],
                        t,
                        Style(i as u8),
                        self.c.style == i as u8,
                    );
                }
            }
            3 => {
                for i in 0..6 {
                    self.btn(
                        [
                            x + ((i % 3) as i32) * 185,
                            y + 78 + (i / 3) as i32 * 43,
                            174,
                            35,
                        ],
                        NAMES[i],
                        Toggle(i),
                        self.profile().cards[i][2] != 0,
                    );
                }
                self.title(x, y + 185, "Собственный виджет");
                let p = self.profile().custom.clone();
                self.btn(
                    [x + 346, y + 182, 203, 32],
                    if p.pos[2] == 0 {
                        "Добавить"
                    } else {
                        "Убрать со стола"
                    },
                    CustomChange(0),
                    p.pos[2] != 0,
                );
                for (i, t) in [
                    "Заголовок",
                    "Вторая строка",
                    "Третья строка",
                    "Ширина",
                    "Цвет",
                ]
                .iter()
                .enumerate()
                {
                    let b = y + 239 + i as i32 * 46;
                    self.s.text([x, b, 249, 33], t, 14, W, false, true);
                    let label = if i < 3 {
                        [
                            "Часы",
                            "Дата",
                            "Память",
                            "Батарея",
                            "Трек",
                            "Таймер",
                            "Скрыть",
                        ][p.rows[i] % 7]
                    } else if i == 3 {
                        ["Узкий", "Средний", "Широкий"][p.width % 3]
                    } else {
                        "Изменить"
                    };
                    self.btn([x + 267, b, 282, 33], label, CustomChange(i + 1), false);
                    if i == 4 {
                        self.s
                            .rect([x + 287, b + 8, 17, 17], THEMES[p.color % 19], 9);
                    }
                }
                self.sub(
                    x,
                    y + 486,
                    "Нажмите на значение, чтобы изменить его. Виджеты можно перетаскивать.",
                );
            }
            4 => {
                self.title(x, y + 79, "Размер значков");
                for (i, t) in ["Маленькие", "Средние", "Большие"].iter().enumerate()
                {
                    self.btn(
                        [x + i as i32 * 184, y + 119, 175, 35],
                        t,
                        DockSize(i as u8),
                        self.c.dock_size == i as u8,
                    );
                }
                self.row(
                    x,
                    y + 186,
                    "Увеличение",
                    "При наведении значки приподнимаются.",
                    !self.c.plain,
                    Plain,
                );
                self.row(
                    x,
                    y + 265,
                    "Открытые окна",
                    "Показывать запущенные приложения внизу.",
                    !self.c.quiet_dock,
                    QuietDock,
                );
                self.row(
                    x,
                    y + 344,
                    "Панель Timor поверх Windows",
                    "Чтобы вернуться, нажмите правой кнопкой по панели.",
                    self.system_bar,
                    Dock,
                );
                self.btn([x, y + 440, 240, 36], "Закрепить приложение", Pin, false);
                self.sub(
                    x,
                    y + 490,
                    "Правая кнопка по закреплённому значку убирает его с панели.",
                );
            }
            5 => {
                self.cover([x, y + 79, 110, 110], c);
                self.s.text(
                    [x + 130, y + 87, 416, 30],
                    if self.track.name.is_empty() {
                        "Нет воспроизведения"
                    } else {
                        &self.track.name
                    },
                    19,
                    W,
                    false,
                    true,
                );
                self.s.text(
                    [x + 130, y + 121, 404, 24],
                    &self.track.artist,
                    14,
                    D,
                    false,
                    false,
                );
                self.btn(
                    [x + 130, y + 155, 196, 34],
                    if self.local.is_empty() {
                        "Выбрать музыку"
                    } else {
                        "Закрыть трек"
                    },
                    Music,
                    false,
                );
                self.btn([x + 339, y + 155, 210, 34], "Загрузить текст", Lrc, false);
                self.row(
                    x,
                    y + 229,
                    "Синхронный текст песен",
                    "Разрешить отправку названия трека и исполнителя в LRCLIB.",
                    self.c.online,
                    Online,
                );
                self.row(
                    x,
                    y + 307,
                    "Открыть мини-плеер",
                    "Управление музыкой в верхней части экрана.",
                    self.island,
                    Island,
                );
                self.btn([x, y + 411, 247, 36], "Настроить эквалайзер", Tab(6), false);
                self.sub(x, y + 483, "Текст из локального файла LRC имеет приоритет.");
            }
            6 => {
                self.sub(
                    x,
                    y + 63,
                    if self.player.is_some() {
                        "Обработка локального трека включена"
                    } else if self.local.is_empty() {
                        "Эквалайзер работает с файлами, открытыми в Timor."
                    } else {
                        "Резервный режим плеера. Эквалайзер недоступен."
                    },
                );
                self.s.rect([x, y + 109, 556, 273], 0x20212a, 13);
                for i in 0..10 {
                    let a = x + 36 + i as i32 * 54;
                    let g = self.c.gains[i];
                    self.s
                        .label([a - 24, y + 131, 48, 25], &format!("{:+}", g), 13, W);
                    let b = y + 255 - (g as f32 * 71. / 9.).round() as i32;
                    self.s.rect([a - 4, y + 184, 8, 142], 0x424452, 4);
                    self.s.rect([a - 4, b, 8, (y + 326 - b).max(1)], c, 4);
                    self.s.rect([a - 9, b - 9, 18, 18], W, 9);
                    self.s.label(
                        [a - 26, y + 341, 52, 21],
                        [
                            "31", "63", "125", "250", "500", "1к", "2к", "4к", "8к", "16к",
                        ][i],
                        12,
                        D,
                    );
                    self.hits.push(([a - 20, y + 171, 40, 170], EqSlide(i)));
                }
                for (i, t) in [
                    "Ровно",
                    "Бас",
                    "Верхи",
                    "Вокал",
                    "Поп",
                    "Рок",
                    "Джаз",
                    "Классика",
                ]
                .iter()
                .enumerate()
                {
                    self.btn(
                        [
                            x + (i % 4) as i32 * 140,
                            y + 400 + (i / 4) as i32 * 41,
                            133,
                            33,
                        ],
                        t,
                        Preset(i),
                        self.c.gains == PRESETS[i],
                    );
                }
                self.btn(
                    [x, y + 495, 206, 32],
                    if self.local.is_empty() {
                        "Открыть музыку"
                    } else {
                        "Закрыть трек"
                    },
                    Music,
                    false,
                );
            }
            8 => {
                self.s.rect([x, y + 78, 555, 91], 0x22232c, 13);
                tray::logo(&mut self.s, x + 17, y + 92, 62);
                self.s.text(
                    [x + 97, y + 94, 444, 28],
                    &format!("Timor   {}", updates::VERSION),
                    21,
                    W,
                    false,
                    true,
                );
                self.s.text(
                    [x + 97, y + 126, 449, 23],
                    "Windows x64     /     Локальные обновления",
                    13,
                    D,
                    false,
                    false,
                );
                self.title(x, y + 187, "Новая версия");
                self.sub(
                    x,
                    y + 217,
                    &self
                        .center
                        .candidate
                        .as_ref()
                        .map(|(v, _)| format!("Доступна версия {v}"))
                        .unwrap_or_else(|| {
                            "Выберите подписанный файл Timor.exe или проверьте папку обновлений."
                                .into()
                        }),
                );
                if self.center.candidate.is_some() {
                    self.btn([x, y + 252, 177, 35], "Установить", Maintenance(3), true);
                } else {
                    self.btn([x, y + 252, 177, 35], "Проверить", Maintenance(0), true);
                }
                self.btn(
                    [x + 185, y + 252, 177, 35],
                    "Выбрать файл",
                    Maintenance(1),
                    false,
                );
                self.btn(
                    [x + 370, y + 252, 185, 35],
                    "Папка обновлений",
                    Maintenance(6),
                    false,
                );
                self.title(x, y + 312, "Предыдущая версия");
                let previous = self.center.previous.as_ref().map(|(v, _)| v.clone());
                self.sub(
                    x,
                    y + 342,
                    if previous.is_some() {
                        "Перед переходом сохраняются программа и данные."
                    } else {
                        "Появится после первого обновления."
                    },
                );
                if let Some(v) = previous {
                    self.btn(
                        [x + 370, y + 312, 185, 35],
                        &if v == "0.4.0" {
                            "Открыть 0.4.0".into()
                        } else {
                            format!("Вернуть {v}")
                        },
                        Maintenance(2),
                        false,
                    );
                }
                self.title(x, y + 388, "Резервные копии");
                self.sub(x, y + 417, &self.center.last.clone());
                self.btn(
                    [x, y + 457, 177, 35],
                    "Создать копию",
                    Maintenance(4),
                    false,
                );
                self.btn(
                    [x + 185, y + 457, 177, 35],
                    "Восстановить",
                    Maintenance(7),
                    false,
                );
                self.btn(
                    [x + 370, y + 457, 185, 35],
                    "Папка копий",
                    Maintenance(5),
                    false,
                );
                if self.status.is_empty() {
                    self.sub(
                        x,
                        y + 508,
                        "При восстановлении выберите desktop.json из папки копии.",
                    );
                }
            }
            _ => {
                self.row(
                    x,
                    y + 84,
                    "Запускать вместе с Windows",
                    "Открывать Timor при входе в систему.",
                    self.autostart,
                    Startup,
                );
                self.row(
                    x,
                    y + 162,
                    "Частота анимации",
                    &format!(
                        "Выбрано {} кадр/с. На батарее максимум 8, в фоне до 3.",
                        self.c.fps
                    ),
                    self.c.fps > 0,
                    Fps,
                );
                self.title(x, y + 256, "Производительность");
                self.sub(
                    x,
                    y + 296,
                    &format!("Рабочий набор Timor   ·   {:.1} МиБ", unsafe {
                        crate::ws()
                    }),
                );
                self.sub(
                    x,
                    y + 331,
                    &format!(
                        "Экран   ·   {} × {}     Память   ·   {:.1} ГиБ",
                        self.s.w, self.s.h, self.gb
                    ),
                );
                self.sub(
                    x,
                    y + 366,
                    if self.low {
                        "Свободно меньше 1 ГиБ. Анимация ограничена."
                    } else if self.ac {
                        "Питание от сети"
                    } else {
                        "Питание от батареи"
                    },
                );
                self.sub(
                    x,
                    y + 452,
                    &format!("Timor {}   ·   Rust   ·   Windows x64", updates::VERSION),
                );
            }
        }
        if !self.status.is_empty() {
            self.s.label([x, y + 532, 555, 22], &self.status, 12, c);
        }
    }
}
