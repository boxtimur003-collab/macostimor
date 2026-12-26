use super::*;
use Act::*;
const W: u32 = 0xf9f9ff;
const S: u32 = 0xc6c7d2;
// Monday first, Gregorian calendar.
fn month(year: i32, m: i32) -> (i32, i32) {
    let prev = year - if m < 3 { 1 } else { 0 };
    let sun = (prev + prev / 4 - prev / 100
        + prev / 400
        + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][m as usize - 1]
        + 1)
        % 7;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    (
        (sun + 6) % 7,
        match m {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        },
    )
}
impl Desk {
    pub fn calendar(&mut self, w: i32) {
        let x = w - 340;
        let y = 40;
        let r = [x, y, 326, 361];
        self.shadow(r, 22);
        self.material(r, 22, 0x1c1c25, 0.22);
        self.hits.push((r, Noop));
        let n = self.now;
        let value = n.wYear as i32 * 12 + n.wMonth as i32 - 1 + self.shell.month;
        let (year, m) = (value / 12, value % 12 + 1);
        let title = [
            "Январь",
            "Февраль",
            "Март",
            "Апрель",
            "Май",
            "Июнь",
            "Июль",
            "Август",
            "Сентябрь",
            "Октябрь",
            "Ноябрь",
            "Декабрь",
        ][m as usize - 1];
        self.s.text(
            [x + 23, y + 13, 190, 34],
            &format!("{title} {year}"),
            19,
            W,
            false,
            true,
        );
        self.icon_button([x + 233, y + 14, 32, 31], '\u{e76b}', Month(-1));
        self.icon_button([x + 269, y + 14, 32, 31], '\u{e76c}', Month(1));
        for (i, day) in ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"]
            .iter()
            .enumerate()
        {
            self.s
                .label([x + 19 + i as i32 * 41, y + 56, 41, 23], day, 12, S);
        }
        let (skip, days) = month(year, m);
        for d in 1..=days {
            let k = d + skip - 1;
            let col = k % 7;
            let r = [x + 23 + col * 41, y + 84 + k / 7 * 35, 33, 33];
            let today = self.shell.month == 0 && d == n.wDay as i32;
            if today {
                self.s.rect(r, 0xff484e, 17);
            }
            self.s.text(
                r,
                &d.to_string(),
                15,
                if today || col < 5 { W } else { S },
                true,
                today,
            );
        }
        self.btn([x + 19, y + 307, 139, 34], "Сегодня", Month(0), false);
        self.btn([x + 167, y + 307, 139, 34], "Часы", Clock, false);
    }
    pub fn controls(&mut self, w: i32) {
        let x = w - 355;
        let y = 40;
        let r = [x, y, 341, 353];
        self.shadow(r, 24);
        self.material(r, 24, 0x161522, 0.29);
        self.hits.push((r, Noop));
        let focus = self.deadline.is_some();
        let tile = |d: &mut Desk, r: R, a: Act| {
            d.hits.push((r, a));
            d.material(
                r,
                16,
                if d.hover == Some(a) {
                    0x585562
                } else {
                    0x272731
                },
                0.16,
            );
        };
        for (k, a, code, label, info, col) in [
            (
                0,
                Focus(0),
                '\u{e708}',
                "Фокус",
                format!("{:02}:{:02}", self.remaining / 60, self.remaining % 60),
                if focus { 0x9e5dee } else { 0x545365 },
            ),
            (
                1,
                Tab(7),
                '\u{e945}',
                "Питание",
                if self.ac {
                    "От сети".to_string()
                } else if self.battery <= 100 {
                    format!("{} %", self.battery)
                } else {
                    "Система".into()
                },
                0x219752,
            ),
        ] {
            let l = x + 14 + k * 161;
            tile(self, [l, y + 14, 152, 78], a);
            self.s.rect([l + 12, y + 34, 37, 37], col, 19);
            self.s.glyph([l + 12, y + 34, 37, 37], code, 18, W);
            self.s
                .text([l + 57, y + 30, 91, 23], label, 14, W, false, true);
            self.s
                .text([l + 57, y + 51, 91, 20], &info, 13, S, false, false);
        }
        tile(self, [x + 14, y + 102, 313, 62], Tab(6));
        self.s
            .text([x + 29, y + 115, 113, 36], "Звук", 15, W, false, true);
        for (k, code, key) in [
            (0, '\u{e74f}', 173),
            (1, '\u{e993}', 174),
            (2, '\u{e995}', 175),
        ] {
            let r = [x + 170 + k * 49, y + 116, 41, 34];
            self.s.rect(r, 0x51515d, 12);
            self.icon_button(r, code, Key(key));
        }
        tile(self, [x + 14, y + 174, 313, 95], Island);
        self.cover([x + 29, y + 189, 64, 64], THEMES[self.profile().color]);
        self.s.text(
            [x + 106, y + 186, 203, 26],
            if self.track.name.is_empty() {
                "Музыка"
            } else {
                &self.track.name
            },
            15,
            W,
            false,
            true,
        );
        self.transport(x + 204, y + 235);
        self.btn([x + 14, y + 283, 150, 48], "Оформление", Tab(2), false);
        self.btn([x + 175, y + 283, 152, 48], "Настройки", Settings, false);
    }
}
#[test]
fn leap_year_and_weekdays() {
    assert_eq!(month(2024, 2), (3, 29));
    assert_eq!(month(2100, 2).1, 28);
    assert_eq!(month(2026, 12), (1, 31));
}
