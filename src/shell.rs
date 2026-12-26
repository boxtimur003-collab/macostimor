use super::*;
use Act::*;
const W: u32 = 0xf5f6fb;
const SOFT: u32 = 0xafb1bb;
pub unsafe fn shortcuts() -> Vec<(String, String, HICON)> {
    let mut slots = vec![];
    for (title, root, file) in [
        ("Проводник", "WINDIR", "explorer.exe"),
        ("Discord", "LOCALAPPDATA", r"Discord\Discord.exe"),
        ("Firefox", "ProgramFiles", r"Mozilla Firefox\firefox.exe"),
        (
            "Google Chrome",
            "ProgramFiles",
            r"Google\Chrome\Application\chrome.exe",
        ),
        ("Steam", "ProgramFiles(x86)", r"Steam\steam.exe"),
        (
            "Яндекс Музыка",
            "LOCALAPPDATA",
            r"Programs\YandexMusic\Яндекс Музыка.exe",
        ),
        ("Telegram", "APPDATA", r"Telegram Desktop\Telegram.exe"),
        (
            "Microsoft Edge",
            "ProgramFiles(x86)",
            r"Microsoft\Edge\Application\msedge.exe",
        ),
        ("Блокнот", "WINDIR", r"System32\notepad.exe"),
        ("Калькулятор", "WINDIR", r"System32\calc.exe"),
    ] {
        let Some(dir) = std::env::var_os(root) else {
            continue;
        };
        let path = PathBuf::from(dir).join(file);
        if path.is_file() {
            let f = path.to_string_lossy().to_string();
            let mut info: SHFILEINFOW = zeroed();
            SHGetFileInfoW(
                wide(&f).as_ptr(),
                0,
                &mut info,
                size_of::<SHFILEINFOW>() as _,
                SHGFI_ICON,
            );
            if !info.hIcon.is_null() {
                slots.push((title.to_owned(), f, info.hIcon));
            }
        }
    }
    slots
}
impl Desk {
    pub fn link(&mut self, r: R, text: &str, act: Act, size: i32, color: u32) {
        self.hits.push((r, act));
        if self.hover == Some(act) {
            self.s.rect(r, 0x35373f, 9);
        }
        self.s.label(r, text, size, color);
    }
    pub fn glass(&mut self, r: R, radius: i32) {
        let [x, y, a, b] = r;
        let (w, h) = (self.size().0, self.size().1);
        let mut tint = mix(0x17181c, THEMES[self.profile().color], 0.3);
        if self.c.solid {
            self.s.card(r);
            return;
        }
        let with_photo = !self.photo.is_empty();
        if with_photo {
            let sx = ((x + a / 2) as f32 / w as f32 * self.s.w as f32)
                .clamp(0., (self.s.w - 1) as f32) as usize;
            let sy = ((y + b / 2) as f32 / h as f32 * self.s.h as f32)
                .clamp(0., (self.s.h - 1) as f32) as usize;
            tint = self.photo[sy * self.s.w as usize + sx];
        }
        self.s.glass(r, tint, radius);
        if with_photo {
            let [x, y, a, b] = r.map(|n| self.s.px(n));
            let sw = self.s.w;
            let sh = self.s.h;
            let rad = self.s.px(radius);
            let buf = self.s.data();
            let blend = [0.6, 0.42, 0.26, 0.1][self.c.dim.min(3) as usize];
            for j in 2..b - 2 {
                if y + j < 0 || y + j >= sh {
                    continue;
                }
                let d = (rad - j.min(b - j)).max(0);
                let dx = rad - (((rad * rad - d * d) as f32).sqrt() as i32) + 2;
                for i in dx..a - dx {
                    if x + i >= 0 && x + i < sw {
                        let k = ((y + j) * sw + x + i) as usize;
                        buf[k] = mix(buf[k], self.photo[k], blend);
                    }
                }
            }
        }
    }
    pub fn meter(&mut self, x: i32, y: i32, w: i32, accent: u32) {
        let live = self.levels.iter().any(|&v| v > 0.015);
        let n = (w - 26) / 3;
        for i in 0..n {
            let f = i as f32 / n as f32;
            let v = self.levels[(f * 59.) as usize];
            let ht = if live {
                3 + (v * 25.) as i32
            } else {
                2 + (4. * (f * 18.).sin().abs() * (f * 143.).cos().abs()) as i32
            };
            let c = if self.c.style % 3 == 0 {
                mix(0xffc7ba, accent, f)
            } else if self.c.style % 3 == 1 {
                mix(0x56eaba, 0xffd69a, f)
            } else {
                0xf6f6f7
            };
            self.s.rect(
                [x + 13 + i * 3, y - ht / 2, 2, ht],
                mix(0x181818, c, if live { 0.95 } else { 0.61 }),
                1,
            );
        }
    }
    fn progress(&mut self, x: i32, y: i32, w: i32, accent: u32) {
        let ms = self.track.seconds.max(0.) as u64;
        let left = (self.track.duration - self.track.seconds).max(0.) as u64;
        let px = if self.track.duration > 0. {
            (w as f64 * (self.track.seconds / self.track.duration).clamp(0., 1.)) as i32
        } else {
            0
        };
        self.s.rect([x, y, w, 3], 0x383940, 2);
        if px > 0 {
            self.s.rect([x, y, px, 3], accent, 2);
        }
        self.s.rect([x + px - 1, y - 1, 5, 5], accent, 3);
        self.hits.push(([x, y - 6, w, 14], Seek));
        self.s.text(
            [x, y + 6, 76, 15],
            &format!("{}:{:02}", ms / 60, ms % 60),
            11,
            SOFT,
            false,
            false,
        );
        self.s.label(
            [x + w - 44, y + 6, 44, 15],
            &format!("−{}:{:02}", left / 60, left % 60),
            11,
            SOFT,
        );
    }
    pub fn seek_to(&mut self, x: i32, y: i32) {
        if self.local.is_empty() {
            return;
        }
        let Some(([a, _, w, _], _)) = self
            .hits
            .iter()
            .rev()
            .find(|(r, k)| *k == Seek && contains(*r, x, y))
        else {
            return;
        };
        let f = ((x - a) as f64 / *w as f64).clamp(0., 1.);
        self.track.seconds = f * self.track.duration;
        if let Some(p) = &self.player {
            p.seek(f)
        } else {
            unsafe {
                mc(&format!(
                    "seek timoraudio to {}",
                    (self.track.seconds * 1000.) as u64
                ));
                if self.track.playing {
                    mc("play timoraudio");
                }
            }
        }
    }
    fn transport(&mut self, x: i32, y: i32) {
        self.s.rect([x - 17, y - 17, 34, 34], 0x2d2c32, 17);
        self.link(
            [x - 17, y - 17, 34, 34],
            if self.track.playing { "Ⅱ" } else { "▶" },
            Key(179),
            15,
            W,
        );
        if self.local.is_empty() {
            self.link([x - 65, y - 15, 37, 30], "◀◀", Key(177), 12, W);
            self.link([x + 28, y - 15, 37, 30], "▶▶", Key(176), 12, W);
        } else {
            self.link([x - 68, y - 14, 51, 28], "Стоп", Music, 12, SOFT);
            self.link([x + 23, y - 14, 63, 28], "Текст", Lrc, 12, SOFT);
        }
    }
    pub fn player(&mut self, x: i32, y: i32, w: i32, accent: u32) {
        self.cover([x + 14, y + 14, 105, 105], accent);
        self.hits.push(([x + 12, y + 12, 110, 110], Music));
        let name = if self.track.name.is_empty() {
            "Открыть музыку"
        } else {
            &self.track.name
        };
        let artist = if self.track.artist.is_empty() {
            "Системный плеер"
        } else {
            &self.track.artist
        };
        self.s
            .text([x + 134, y + 19, w - 145, 26], name, 17, W, false, true);
        self.s.text(
            [x + 134, y + 46, w - 147, 19],
            artist,
            13,
            SOFT,
            false,
            false,
        );
        self.hits.push(([x + 131, y + 15, w - 141, 50], Island));
        self.transport(x + 204, y + 93);
        self.meter(x, y + 139, w, accent);
        self.progress(x + 14, y + 158, w - 28, accent);
    }
    pub fn cover(&mut self, r: R, accent: u32) {
        if let Some(pic) = self.track.pic.as_ref() {
            self.s.bitmap(r, pic, 128, 128);
        } else {
            let [x, y, w, h] = r.map(|n| self.s.px(n));
            let (sw, sh) = (self.s.w, self.s.h);
            if x < 0 || y < 0 || x + w > sw || y + h > sh || self.drag.is_some() {
                self.s.art(r, accent, 0);
                return;
            }
            unsafe {
                GdiFlush();
            }
            if let Some((_, _, _, art)) = self
                .still
                .iter()
                .find(|(col, a, b, _)| *col == accent && w == *a && h == *b)
            {
                let buf = self.s.data();
                for j in 0..h as usize {
                    let k = (y as usize + j) * sw as usize + x as usize;
                    buf[k..k + w as usize]
                        .copy_from_slice(&art[j * w as usize..(j + 1) * w as usize]);
                }
            } else {
                self.s.art(r, accent, 0);
                if self.still.len() >= 8 {
                    self.still.clear();
                }
                let mut art = Vec::with_capacity((w * h) as usize);
                let buf = self.s.data();
                for j in 0..h {
                    let k = ((y + j) * sw + x) as usize;
                    art.extend_from_slice(&buf[k..k + w as usize]);
                }
                self.still.push((accent, w, h, art));
            }
        }
    }
    pub fn memory(&mut self, x: i32, y: i32, w: i32, c: u32) {
        self.cover([x + 19, y + 16, 130, 130], mix(c, 0x09090c, 0.52));
        let z = self.s.scale;
        unsafe {
            GdiFlush();
        }
        for i in 0..64 {
            let a = i as f32 * std::f32::consts::TAU / 64.;
            self.s.dot(
                (x as f32 + 84. + a.sin() * 53.) * z,
                (y as f32 + 76. - a.cos() * 53.) * z,
                1.7 * z,
                if i * 100 < self.ram * 64 { c } else { 0x53444e },
            );
        }
        let txt = format!("{}%", self.ram);
        self.s.label([x + 1, y + 55, w, 43], &txt, 31, 0x222029);
        self.s.label([x, y + 53, w, 43], &txt, 31, W);
        self.s.rect([x + 11, y + 127, w - 22, 27], 0x101015, 5);
        for (i, b) in self.history.iter().enumerate() {
            let h = 2 + *b as i32 * 24 / 100;
            self.s.rect(
                [x + 12 + i as i32 * 4, y + 153 - h, 3, h],
                mix(c, 0x311017, (i as f32 / 36. - 0.85).abs() * 0.8),
                1,
            );
        }
        self.s
            .text([x + 12, y + 159, 44, 17], "ОЗУ", 11, W, false, true);
        self.s.label(
            [x + 55, y + 159, 106, 17],
            &format!(
                "{:.1} / {:.1} ГБ",
                self.gb * self.ram as f64 / 100.,
                self.gb
            ),
            11,
            W,
        );
    }
    pub fn timer(&mut self, x: i32, y: i32, w: i32, c: u32) {
        unsafe {
            GdiFlush();
        }
        for j in 0..60 {
            let q = std::f32::consts::TAU * j as f32 / 60.;
            let a = if j % 5 == 0 { 54. } else { 57. };
            let cx = x as f32 + w as f32 / 2.;
            let cy = y as f32 + 78.;
            self.s.stroke(
                cx + a * q.sin(),
                cy - a * q.cos(),
                cx + 64. * q.sin(),
                cy - 64. * q.cos(),
                1.18,
                if j * self.total < self.remaining * 60 {
                    c
                } else {
                    0x403c44
                },
            );
        }
        self.s.label([x, y + 42, w, 17], "ФОКУС", 10, SOFT);
        self.s.label(
            [x, y + 58, w, 37],
            &format!("{:02}:{:02}", self.remaining / 60, self.remaining % 60),
            29,
            W,
        );
        self.link(
            [x + w / 2 - 33, y + 96, 66, 23],
            if self.deadline.is_some() {
                "Пауза"
            } else {
                "Старт"
            },
            Focus(0),
            13,
            W,
        );
        for (k, min) in [5, 15, 25, 50].iter().enumerate() {
            let r = [x + 13 + 36 * k as i32, y + 149, 31, 25];
            let on = self.total == min * 60;
            self.s.rect(r, if on { c } else { 0x232327 }, 13);
            self.link(
                r,
                &min.to_string(),
                Focus(*min),
                12,
                if on { 0x120e13 } else { W },
            );
        }
    }
    pub fn analog(&mut self, x: i32, y: i32, w: i32) {
        let (cx, cy) = (x as f32 + w as f32 / 2., y as f32 + 92.);
        let tau = std::f32::consts::TAU;
        for i in 0..12 {
            let q = tau * i as f32 / 12.;
            let a = (cx + q.sin() * 66.) as i32;
            let b = (cy - q.cos() * 66.) as i32;
            self.s.label(
                [a - 18, b - 10, 36, 20],
                [
                    "XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI",
                ][i],
                13,
                W,
            );
        }
        unsafe {
            GdiFlush();
        }
        for (f, n, t) in [
            (
                (self.now.wHour % 12) as f32 / 12. + self.now.wMinute as f32 / 720.,
                37.,
                2.2,
            ),
            (self.now.wMinute as f32 / 60., 55., 1.3),
        ] {
            self.s.stroke(
                cx,
                cy,
                cx + (tau * f).sin() * n,
                cy - (tau * f).cos() * n,
                t,
                W,
            );
        }
    }
    pub fn face(&mut self, x: i32, y: i32, c: u32) {
        self.s.text(
            [x + 14, y + 7, 200, 19],
            "●   СИГНАЛ   /   01",
            10,
            SOFT,
            false,
            true,
        );
        self.s.rect([x + 12, y + 30, 156, 156], 0x090a10, 78);
        let z = self.s.scale;
        unsafe {
            GdiFlush();
        }
        for j in 0..2 {
            for k in 0..7 {
                for l in 0..6 {
                    if ((k == 0 || k == 6) && l == 0) || (l == 5 && (1..6).contains(&k)) {
                        continue;
                    }
                    self.s.dot(
                        (x + 44 + j * 54 + k * 6) as f32 * z,
                        (y + 77 + l * 6) as f32 * z,
                        z * 2.7,
                        W,
                    );
                }
            }
            for i in 0..2 {
                self.s.dot(
                    (x + 46 + j * 80 + i * 6) as f32 * z,
                    (y + 123) as f32 * z,
                    z * 2.8,
                    c,
                );
            }
        }
        for i in 0..3 {
            for j in 0..2 {
                self.s.dot(
                    (x + 84 + i * 6) as f32 * z,
                    (y + 136 + j * 6) as f32 * z,
                    z * 2.6,
                    W,
                );
            }
        }
        self.s.glass([x + 180, y + 47, 170, 105], c, 10);
        self.cover([x + 190, y + 58, 62, 62], c);
        for j in 0..24 {
            let h = 3 + ((j as f32 * 0.41).sin().abs() * 18.) as i32;
            self.s.rect([x + 261 + j * 3, y + 89 - h / 2, 2, h], c, 1);
        }
        self.s.text(
            [x + 192, y + 126, 148, 18],
            if self.track.name.is_empty() {
                "Нет воспроизведения"
            } else {
                &self.track.name
            },
            11,
            SOFT,
            false,
            true,
        );
        self.transport(x + 236, y + 186);
    }
    pub fn top(&mut self, w: i32, clock: &str, date: &str, c: u32) {
        self.glass([17, 11, 166, 32], 11);
        self.hits.push(([21, 13, 36, 27], Settings));
        tray::logo(&mut self.s, 26, 14, 25);
        self.link([60, 13, 114, 27], "Проводник", App(0), 12, W);
        let x = w / 2 - 98;
        self.glass([x, -8, 196, 45], 13);
        self.cover([x + 11, 5, 24, 24], c);
        let title = if self.deadline.is_some() {
            format!("{:02}:{:02}", self.remaining / 60, self.remaining % 60)
        } else {
            clock.to_owned()
        };
        self.s.label([x + 38, 3, 118, 27], &title, 14, W);
        self.s.rect([x + 124, 15, 5, 5], c, 3);
        for i in 0..5 {
            let n = 4 + [0, 5, 11, 6, 2][i];
            self.s
                .rect([x + 162 + i as i32 * 4, 17 - n / 2, 2, n], c, 1);
        }
        self.hits.push(([x, 0, 196, 37], Island));
        let a = w - 390;
        self.glass([a, 11, 373, 32], 11);
        self.link([a + 4, 13, 31, 27], "⌄", Settings, 15, W);
        self.link([a + 37, 13, 34, 27], "−", Key(174), 17, W);
        self.link([a + 71, 13, 34, 27], "+", Key(175), 16, W);
        self.s.rect([a + 112, 20, 1, 14], 0x42424b, 0);
        let layout = unsafe {
            GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), null_mut())) as usize
                & 0x3ff
        };
        self.s.label(
            [a + 119, 13, 65, 27],
            match layout {
                25 => "РУС",
                9 => "АНГ",
                34 => "УКР",
                7 => "НЕМ",
                _ => "Язык",
            },
            11,
            SOFT,
        );
        let battery = if self.battery <= 100 {
            format!("{}%", self.battery)
        } else {
            "Сеть".into()
        };
        self.s.label([a + 176, 13, 51, 27], &battery, 11, W);
        self.s.rect([a + 230, 21, 20, 10], 0x64666e, 3);
        self.s.rect(
            [a + 232, 23, 16 * self.battery.min(100) as i32 / 100, 6],
            if self.ac { 0x8cdfaa } else { W },
            1,
        );
        self.s.rect([a + 261, 20, 1, 14], 0x42424b, 0);
        self.link([a + 267, 13, 101, 27], date, Clock, 11, W);
    }
    pub fn island_panel(&mut self, w: i32, c: u32) {
        let x = w / 2 - 188;
        let y = 0;
        self.s.glass([x, -12, 376, 282], c, 23);
        self.hits.push(([x, 0, 376, 270], Island));
        self.cover([x + 18, y + 18, 66, 66], c);
        self.hits.push(([x + 18, 18, 66, 66], Music));
        self.s.text(
            [x + 97, 25, 245, 25],
            if self.track.name.is_empty() {
                "Открыть музыку"
            } else {
                &self.track.name
            },
            17,
            W,
            false,
            true,
        );
        self.s.text(
            [x + 97, 52, 239, 18],
            if self.track.artist.is_empty() {
                "Системный плеер"
            } else {
                &self.track.artist
            },
            13,
            SOFT,
            false,
            false,
        );
        self.hits.push(([x + 95, 18, 240, 65], Music));
        self.link([x + 339, 7, 30, 30], "×", Island, 18, SOFT);
        self.meter(x, 100, 376, c);
        self.progress(x + 17, 118, 342, c);
        self.transport(x + 188, 164);
        self.link([x + 20, 150, 78, 28], "Файл", Music, 13, SOFT);
        self.link([x + 276, 150, 80, 28], "Текст", Lrc, 13, SOFT);
        let pos = self
            .words
            .partition_point(|p| p.0 <= (self.track.seconds * 1000.) as u32);
        if self.words.is_empty() {
            self.s.label(
                [x + 18, 205, 340, 32],
                "Выберите файл с текстом песни",
                13,
                SOFT,
            );
            self.hits.push(([x + 18, 205, 340, 32], Lrc));
        } else {
            for k in 0..3 {
                if let Some((_, line)) = self.words.get(pos.saturating_sub(1) + k) {
                    self.s.label(
                        [x + 18, 191 + 23 * k as i32, 340, 23],
                        line,
                        if k == 0 { 15 } else { 13 },
                        if k == 0 { W } else { SOFT },
                    );
                }
            }
        }
    }
}

impl Desk {
    pub unsafe fn dock(&mut self, w: i32, h: i32, accent: u32) {
        let size = [30, 38, 46][self.c.dock_size.min(2) as usize];
        let step = size + 6;
        let mut items = vec![(Key(91), "Пуск".to_owned(), null_mut())];
        for (j, (title, _, icon)) in self.quick.iter().enumerate() {
            items.push((Quick(j), title.clone(), *icon));
        }
        if self.quick.is_empty() {
            items.push((App(0), "Проводник".into(), null_mut()));
        }
        for (j, ic) in self.icons.iter().enumerate() {
            items.push((
                User(j),
                PathBuf::from(&self.c.pins[j])
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                *ic,
            ));
        }
        if !self.c.quiet_dock {
            for &(hw, ref title) in &self.tasks {
                if (items.len() as i32 + 5) * step > w - 30 {
                    break;
                }
                let icon = GetClassLongPtrW(hw, GCLP_HICON) as HICON;
                items.push((Window(hw), title.clone(), icon));
            }
        }
        items.extend([
            (Island, "Музыка".into(), null_mut()),
            (Pin, "Закрепить".to_owned(), null_mut()),
            (Settings, "Настройки Timor".into(), null_mut()),
            (Bin, "Корзина".into(), null_mut()),
        ]);
        let width = items.len() as i32 * step + 12;
        let start = (w - width) / 2;
        let y = h - size - 16;
        self.glass([start, y - 7, width, size + 14], 15);
        for (i, (a, name, icon)) in items.iter().enumerate() {
            let over = Some(*a) == self.hover;
            let x = start + 9 + i as i32 * step;
            let extra = if over && !self.c.plain { 10 } else { 0 };
            let [u, v, n] = [x - extra / 2, y - extra, size + extra];
            self.hits.push(([x - 2, y - 8, step, size + 17], *a));
            if !icon.is_null() {
                let sz = self.s.px(n);
                DrawIconEx(
                    self.s.dc,
                    self.s.px(u),
                    self.s.px(v),
                    *icon,
                    sz,
                    sz,
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
            } else {
                match a {
                    Key(91) => {
                        self.s.rect([u, v, n, n], 0xe8f1ff, 9);
                        let l = n / 3;
                        for k in 0..2 {
                            for j in 0..2 {
                                self.s.rect(
                                    [u + n / 6 + k * (l + 1), v + n / 6 + j * (l + 1), l, l],
                                    if k + j == 0 { 0x36baff } else { 0x087bef },
                                    2,
                                );
                            }
                        }
                    }
                    Settings => tray::logo(&mut self.s, u, v, n),
                    Island => {
                        self.s.rect([u, v, n, n], 0x25d56c, n / 2);
                        self.s.label([u, v - 1, n, n], "♫", n * 2 / 3, 0x0c251a);
                    }
                    Pin => {
                        self.s.rect([u, v, n, n], 0xe6e5f1, 9);
                        for j in 0..3 {
                            for k in 0..3 {
                                self.s.rect(
                                    [u + n / 7 + k * n / 4, v + n / 7 + j * n / 4, n / 5, n / 5],
                                    [
                                        0xee5f61, 0xffb24f, 0x86c87b, 0x56b0fa, 0xb580df, 0xe3759d,
                                        0x27baa2, 0x57b8fd, 0x585cf1,
                                    ][(j * 3 + k) as usize],
                                    3,
                                );
                            }
                        }
                    }
                    Bin => {
                        self.s.rect([u + 6, v + 7, n - 12, n - 8], 0xd4dce6, 6);
                        self.s.rect([u + 3, v + 4, n - 6, 6], W, 3);
                        self.s.rect([u + n / 2 - 5, v, 10, 5], 0xb8c3d1, 2);
                        for j in 0..3 {
                            self.s
                                .rect([u + n / 3 + j * n / 6, v + 14, 2, n - 19], 0x939fae, 1);
                        }
                    }
                    _ => {
                        self.s.rect([u, v, n, n], 0x394251, 9);
                        self.s.label(
                            [u, v, n, n],
                            &name.chars().take(2).collect::<String>(),
                            15,
                            W,
                        );
                    }
                }
            }
            if matches!(a, Window(_)) {
                self.s
                    .rect([x + size / 2 - 3, y + size + 2, 6, 3], accent, 2);
            }
            if over {
                let tw = (name.chars().count() as i32 * 8 + 27).clamp(80, 242);
                let a = (x + size / 2 - tw / 2).clamp(2, w - tw);
                self.s.glass([a, v - 44, tw, 32], 0x535363, 10);
                self.s.label([a + 7, v - 44, tw - 14, 32], name, 12, W);
            }
        }
    }
}
