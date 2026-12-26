use super::*;
#[derive(Clone, Serialize, Deserialize)]
pub struct Custom {
    pub pos: [i32; 3],
    pub rows: [usize; 3],
    pub width: usize,
    pub color: usize,
}
impl Default for Custom {
    fn default() -> Self {
        Self {
            pos: [24, 528, 0],
            rows: [0, 1, 3],
            width: 1,
            color: 1,
        }
    }
}
impl Custom {
    pub fn change(&mut self, i: usize) {
        match i {
            0 => self.pos[2] ^= 1,
            1..=3 => self.rows[i - 1] = (self.rows[i - 1] % 7 + 1) % 7,
            4 => self.width = (self.width % 3 + 1) % 3,
            5 => self.color = (self.color % 19 + 1) % 19,
            _ => *self = Default::default(),
        }
    }
    pub fn dims(&self) -> (i32, i32) {
        let h = self
            .rows
            .iter()
            .enumerate()
            .map(|(i, f)| {
                if *f % 7 == 6 {
                    0
                } else if i == 0 {
                    53
                } else {
                    33
                }
            })
            .sum::<i32>();
        ([220, 294, 360][self.width % 3], h.max(35) + 34)
    }
}
pub fn movie(s: &str) -> bool {
    matches!(
        s.rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "mp4" | "m4v" | "wmv"
    )
}
impl Desk {
    pub fn custom_card(&mut self, clock: &str, date: &str) {
        let c = self.profile().custom.clone();
        if c.pos[2] == 0 {
            return;
        }
        let r = self.bounds(6);
        let [x, y, w, h] = r;
        self.hits.push((r, Act::Drag(6)));
        self.s.card(r);
        let color = THEMES[c.color % 19];
        self.s.rect([x + 12, y + 16, 3, h - 32], color, 2);
        let mut v = y + 16;
        for (i, field) in c.rows.iter().enumerate() {
            let msg = match *field % 7 {
                0 => clock.to_owned(),
                1 => date.to_owned(),
                2 => format!("Память   {}%", self.ram),
                3 => {
                    if self.battery <= 100 {
                        format!(
                            "{}   {}%",
                            if self.ac {
                                "От сети"
                            } else {
                                "Батарея"
                            },
                            self.battery
                        )
                    } else {
                        "Питание от сети".into()
                    }
                }
                4 => {
                    if self.track.name.is_empty() {
                        "Нет трека".into()
                    } else {
                        self.track.name.clone()
                    }
                }
                5 => format!(
                    "Фокус   {:02}:{:02}",
                    self.remaining / 60,
                    self.remaining % 60
                ),
                _ => continue,
            };
            let height = if i == 0 { 53 } else { 33 };
            self.s.text(
                [x + 29, v, w - 43, height],
                &msg,
                if i == 0 { 31 } else { 16 },
                if i == 0 { color } else { 0xe0e4ef },
                false,
                true,
            );
            v += height;
        }
        if v == y + 16 {
            self.s.label(r, "Выберите поля", 16, color);
        }
    }
}
