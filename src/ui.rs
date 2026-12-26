use super::*;
use Act::*;
const WHITE: u32 = 0xf5f6fb;

impl Desk {
    pub fn btn(&mut self, r: R, text: &str, a: Act, on: bool) {
        self.hits.push((r, a));
        let c = 0x1678ef;
        self.s.rect(
            r,
            if on {
                c
            } else if self.hover == Some(a) {
                0x393e4d
            } else {
                0x414147
            },
            9,
        );
        self.s.label(r, text, 13, WHITE);
    }
    pub fn bounds(&self, i: usize) -> R {
        let [mut x, y, _] = if i == 6 {
            self.profile().custom.pos
        } else {
            self.profile().cards[i]
        };
        let (w, h) = if i == 6 {
            self.profile().custom.dims()
        } else {
            DIMS[i]
        };
        let (vw, vh) = self.size();
        if x < 0 {
            x = vw.saturating_add(x) - w;
        }
        [
            x.clamp(6, (vw - w - 6).max(6)),
            y.clamp(56, (vh - 88 - h).max(56)),
            w,
            h,
        ]
    }
    pub fn size(&self) -> (i32, i32) {
        (
            (self.s.w as f32 / self.s.scale) as i32,
            (self.s.h as f32 / self.s.scale) as i32,
        )
    }
    pub unsafe fn paint(&mut self, dt: f32) {
        GdiFlush();
        let accent = THEMES[self.profile().color];
        let m = self.profile().scene;
        if self.c.fps > 0 {
            self.phase += dt.min(0.35) * 0.46;
        }
        let peak = if self.track.playing
            || self.levels[59] > 0.01
            || self.last_peak.elapsed().as_millis() >= 225
        {
            self.last_peak = Instant::now();
            self.audio.peak()
        } else {
            0.
        };
        self.levels.rotate_left(1);
        self.levels[59] = peak;
        // Cache widget surfaces separately from the animated audio meter.
        let quiet = self.drag.is_none() && self.eq_drag.is_none() && self.shell.moving.is_none();
        let reuse = quiet && !self.cached.is_empty();
        let music = self.levels.iter().any(|&v| v > 0.015);
        if !quiet {
            self.cached.clear();
        }
        if quiet && self.cached.is_empty() {
            self.s.data().fill(EMPTY);
            let saved = self.levels;
            self.levels = [0.; 60];
            self.widgets(0.);
            self.levels = saved;
            GdiFlush();
            let pix = self.s.data();
            let mut i = 0;
            while i < pix.len() {
                if pix[i] == EMPTY {
                    i += 1;
                    continue;
                }
                let from = i;
                while i < pix.len() && pix[i] != EMPTY {
                    i += 1;
                }
                self.cached.push((from, pix[from..i].to_vec()));
            }
        }
        if let Some(v) = self.video.as_mut() {
            let elapsed = self.vid_time.elapsed().as_secs_f32();
            self.vid_time = Instant::now();
            if !v.paint(&mut self.s, if self.c.fps == 0 { 0. } else { elapsed }) {
                self.video = None;
                self.s.data().fill(0x040509);
                self.status = "Не удалось открыть видео".into();
            }
        } else if reuse && m == 0 && self.photo.is_empty() {
            let (w, h) = (self.s.w, self.s.h);
            let u = (w as f32 * 0.4825).min(h as f32 * 0.8232);
            let half = (0.655 * u) as i32 + 12;
            let high = (0.54 * u) as i32 + 12;
            let (l, r) = (
                (w / 2 - half).max(0) as usize,
                (w / 2 + half).min(w) as usize,
            );
            let cy = (h as f32 * 0.49) as i32;
            let buf = self.s.data();
            for j in (cy - high).max(0)..(cy + high).min(h) {
                let p = (j * w) as usize;
                buf[p + l..p + r].fill(0x040509);
            }
        } else if self.photo.is_empty() {
            self.s.data().fill(0x040509);
        } else {
            self.s.data().copy_from_slice(&self.photo);
        }
        self.s.scene(
            m,
            accent,
            self.phase,
            if self.c.fps == 0 { 0. } else { peak },
        );
        if quiet {
            let buf = self.s.data();
            for (i, line) in &self.cached {
                buf[*i..*i + line.len()].copy_from_slice(line);
            }
            if music
                && !self.clock
                && self.front().is_none()
                && self.shell.menu.is_none()
                && !self.pad.open
            {
                let (w, _) = self.size();
                if self.profile().cards[2][2] != 0 {
                    let [x, y, a, _] = self.bounds(2);
                    if self.hit(x + a / 2, y + 139) == Some(Drag(2)) {
                        self.meter(x, y + 139, a, accent);
                    }
                }
                if self.island {
                    self.meter(w / 2 - 188, 100, 376, accent);
                }
                for j in 0..5 {
                    let n = 4 + (self.levels[59 - j] * 17.) as i32;
                    self.s
                        .rect([w / 2 + 64 + 4 * j as i32, 17 - n / 2, 2, n], accent, 2);
                }
                GdiFlush();
            }
        } else {
            self.widgets(peak);
        }
    }
    unsafe fn widgets(&mut self, _peak: f32) {
        let (w, h) = self.size();
        let accent = THEMES[self.profile().color];

        let n = self.now;
        let clock = format!("{:02}:{:02}", n.wHour, n.wMinute);
        let date = format!(
            "{}, {} {}",
            ["вс", "пн", "вт", "ср", "чт", "пт", "сб"][n.wDayOfWeek as usize],
            n.wDay,
            [
                "",
                "января",
                "февраля",
                "марта",
                "апреля",
                "мая",
                "июня",
                "июля",
                "августа",
                "сентября",
                "октября",
                "ноября",
                "декабря"
            ][n.wMonth as usize]
        );
        self.hits.clear();
        if self.clock {
            self.hits.push(([0, 0, w, h], Clock));
            self.s.card([w / 2 - 200, h / 2 - 107, 400, 214]);
            self.s
                .label([w / 2 - 200, h / 2 - 97, 400, 126], &clock, 106, WHITE);
            self.s
                .label([w / 2 - 200, h / 2 + 40, 400, 32], &date, 23, accent);
            return;
        }
        for i in 0..6 {
            if self.profile().cards[i][2] == 0 {
                continue;
            }
            let r = self.bounds(i);
            let [x, y, a, b] = r;
            self.hits.push((r, Drag(i)));
            self.shadow(r, 23);
            self.material(
                r,
                23,
                0x151725,
                [0.48, 0.34, 0.21, 0.10][self.c.dim.min(3) as usize],
            );
            match i {
                0 => self.memory(x, y, a, accent),
                1 => self.timer(x, y, a, accent),
                2 => self.player(x, y, a, accent),
                3 => self.analog(x, y, a),
                4 => self.face(x, y, accent),
                _ => {
                    self.s
                        .text([x + 15, y + 9, 174, 25], "ЗАМЕТКА", 12, accent, false, true);
                    self.btn([x + a - 96, y + 10, 84, 24], "Изменить", Note, false);
                    for (k, line) in self.c.note.lines().take(4).enumerate() {
                        self.s.text(
                            [x + 16, y + 41 + k as i32 * 21, a - 32, 21],
                            line,
                            14,
                            WHITE,
                            false,
                            false,
                        );
                    }
                }
            }
            let _ = b;
        }
        if self.pad.open {
            self.hits.clear();
            self.launchpad(w, h);
            return;
        }
        self.custom_card(&clock, &date);
        for i in [1 - self.shell.top, self.shell.top] {
            if self.visible(i) {
                self.window(i);
            }
        }
        self.top(w, &clock, &date, accent);
        self.dock(w, h);
        if self.island {
            self.hits.push(([0, 33, w, h - 33], Dismiss));
            self.island_panel(w, accent);
        }
        self.popup(w);
    }
}
