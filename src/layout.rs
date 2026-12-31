//! Widget layout and timers. Positions are relative to the primary work area.
use std::{fs, path::PathBuf};
pub const NAMES: [&str; 7] = [
    "Память",
    "Фокус",
    "Музыка",
    "Часы",
    "Аккумулятор",
    "Процессор",
    "Календарь",
];
pub const NUM: usize = NAMES.len();
pub const SIZES: [i32; 3] = [148, 182, 208];
pub const FIRST: [usize; 4] = [0, 1, 2, 3];
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Layout {
    pub size: usize,
    pub mode: usize,
    pub visible: bool,
    pub island: bool,
    pub pos: [Option<(i32, i32)>; NUM],
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            size: 1,
            mode: 0,
            visible: true,
            island: true,
            pos: [None; NUM],
        }
    }
}
pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/timor")
}
impl Layout {
    pub fn active(&self) -> bool {
        self.visible && (self.island || self.pos.iter().any(Option::is_some))
    }
    pub fn load() -> Self {
        Self::decode(&fs::read_to_string(dir().join("widgets")).unwrap_or_default())
    }
    pub(crate) fn decode(raw: &str) -> Self {
        let mut v = Self::default();
        let mut lines = raw.lines();
        let vals = |s: &str| {
            s.split_ascii_whitespace()
                .map(str::parse::<i32>)
                .collect::<Result<Vec<_>, _>>()
                .unwrap_or_default()
        };
        let header = vals(lines.next().unwrap_or(""));
        if let [size @ 0..=2, mode @ 0..=3, show @ 0..=1, options @ ..] = header.as_slice() {
            v.island = match options {
                [] => true,
                [0] => false,
                _ => return v,
            };
            v.size = *size as usize;
            v.mode = *mode as usize;
            v.visible = *show == 1
        } else {
            return v;
        }
        for line in lines.take(NUM) {
            if let [n, x @ 0..=10000, y @ 0..=10000] = vals(line).as_slice() {
                if let Some(p) = v.pos.get_mut(*n as usize) {
                    *p = Some((*x, *y))
                }
            }
        }
        v
    }
    pub(crate) fn encode(&self) -> String {
        let mut raw = format!(
            "{} {} {}{}\n",
            self.size,
            self.mode,
            self.visible as u8,
            if self.island { "" } else { " 0" }
        );
        for (n, item) in self.pos.iter().enumerate() {
            if let Some((x, y)) = item {
                raw.push_str(&format!("{n} {x} {y}\n"))
            }
        }
        raw
    }
    pub fn store(&self) -> std::io::Result<()> {
        fs::create_dir_all(dir())?;
        let temp = dir().join(format!("widgets-{}.tmp", std::process::id()));
        fs::write(&temp, self.encode())?;
        fs::rename(temp, dir().join("widgets"))
    }
    pub fn side(&self, w: i32, h: i32) -> i32 {
        let count = self
            .pos
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if p.is_none() {
                    0
                } else if i == 2 {
                    2
                } else {
                    1
                }
            })
            .sum::<i32>();
        let mut side = SIZES[self.size].min((w - 52) / 2).min(h - 32);
        while side > 98 && ((w - 20) / (side + 12)) * ((h - 20) / (side + 12)) < count {
            side -= 2
        }
        side.max(96)
    }
    pub fn bounds(&self, i: usize, w: i32, h: i32) -> (i32, i32, i32, i32) {
        let s = self.side(w, h);
        let width = if i == 2 { s * 2 + 12 } else { s };
        (width, s, (w - width - 32).max(1), (h - s - 32).max(1))
    }
    pub fn absolute(&self, i: usize, w: i32, h: i32) -> Option<(i32, i32, i32, i32)> {
        let (x, y) = self.pos[i]?;
        let (width, s, dx, dy) = self.bounds(i, w, h);
        Some((
            16 + (x * dx + 5000) / 10000,
            16 + (y * dy + 5000) / 10000,
            width,
            s,
        ))
    }
    pub fn place(&mut self, i: usize, x: i32, y: i32, w: i32, h: i32) {
        let (_, _, dx, dy) = self.bounds(i, w, h);
        self.pos[i] = Some((
            ((x - 16).clamp(0, dx) * 10000 + dx / 2) / dx,
            ((y - 16).clamp(0, dy) * 10000 + dy / 2) / dy,
        ))
    }
    pub fn arrange(&mut self, w: i32, h: i32, reset: bool) {
        let prev = *self;
        let mut taken = Vec::<(i32, i32, i32, i32)>::new();
        for i in [2, 0, 1, 3, 4, 5, 6] {
            let Some((old_x, old_y, width, s)) = self.absolute(i, w, h) else {
                continue;
            };
            let step = s + 12;
            let default = match i {
                2 => (16, 16 + step),
                3 => (w - width - 16, 16),
                6 => (w - width - 16, 16 + step),
                1 => (16 + step, 16),
                _ => (16, 16),
            };
            let (x, y) = if reset || prev.pos[i] == Some((9999, 9999)) {
                default
            } else {
                (old_x, old_y)
            };
            let free = |x: i32, y: i32| {
                x >= 16
                    && y >= 16
                    && x + width <= w - 16
                    && y + s <= h - 16
                    && taken.iter().all(|&(a, b, c, d)| {
                        x + width + 8 <= a || a + c + 8 <= x || y + s + 8 <= b || b + d + 8 <= y
                    })
            };
            let mut spot = None;
            if free(x, y) {
                spot = Some((x, y))
            } else {
                'grid: for row in 0..h / step + 1 {
                    for col in 0..w / step + 1 {
                        for px in [16 + col * step, w - 16 - width - col * step] {
                            let py = 16 + row * step;
                            if free(px, py) {
                                spot = Some((px, py));
                                break 'grid;
                            }
                        }
                    }
                }
            }
            let (a, b) = spot.unwrap_or((x, y));
            self.place(i, a, b, w, h);
            taken.push(self.absolute(i, w, h).unwrap())
        }
    }
}
#[derive(Default, Debug)]
pub struct Focus {
    pub left: u32,
    pub deadline: Option<u64>,
}
impl Focus {
    pub fn set(&mut self, m: u32) {
        self.left = m * 60;
        self.deadline = None
    }
    pub fn toggle(&mut self, now: u64) {
        if let Some(end) = self.deadline.take() {
            self.left = end.saturating_sub(now) as u32
        } else {
            if self.left == 0 {
                self.set(25)
            }
            self.deadline = Some(now + self.left as u64)
        }
    }
    pub fn tick(&mut self, now: u64) -> bool {
        if let Some(t) = self.deadline {
            self.left = t.saturating_sub(now) as u32;
            if self.left == 0 {
                self.deadline = None;
                return true;
            }
        }
        false
    }
}
pub fn memory(input: &str) -> Option<(u64, u64)> {
    let value = |key: &str| {
        input
            .lines()
            .find(|l| l.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse::<u64>()
            .ok()
    };
    let total = value("MemTotal:")?;
    let free = value("MemAvailable:")?;
    if total > 0 && total >= free {
        Some((total - free, total))
    } else {
        None
    }
}
pub fn cpu(line: &str) -> Option<(u64, u64)> {
    let vals = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    Some((vals.iter().sum(), vals.get(3)? + vals.get(4)?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_roundtrip() {
        let mut a = Layout::default();
        a.pos[3] = Some((3456, 101));
        assert_eq!(Layout::decode(&a.encode()), a);
        assert_eq!(Layout::decode("9 1 4\n-9 5 1"), Layout::default());
        assert_eq!(
            Layout::decode("1 0 1\n10 0 0\n2 -1 10001"),
            Layout::default()
        )
    }
    #[test]
    fn island_and_glass_roundtrip() {
        let v = Layout::decode("1 3 1 0\n3 10000 0\n");
        assert!(!v.island && v.mode == 3);
        assert_eq!(Layout::decode(&v.encode()), v);
        assert!(Layout::decode("1 0 1").island);
    }
    #[test]
    fn default_positions() {
        let mut a = Layout::decode("1 0 1\n0 9999 9999\n1 9999 9999\n2 9999 9999\n3 9999 9999");
        a.arrange(1920, 950, false);
        assert!(a.active());
        assert_eq!(a.absolute(0, 1920, 950), Some((16, 16, 182, 182)));
        assert_eq!(a.absolute(1, 1920, 950), Some((210, 16, 182, 182)));
        assert_eq!(a.absolute(2, 1920, 950), Some((16, 210, 376, 182)));
        assert_eq!(a.absolute(3, 1920, 950), Some((1722, 16, 182, 182)));
        let copy = a;
        a.arrange(1920, 950, false);
        assert_eq!(a, copy);
        a.visible = false;
        assert!(!a.active())
    }
    #[test]
    fn pack_all() {
        for (w, h) in [
            (1920, 970),
            (1366, 668),
            (1280, 620),
            (1024, 640),
            (800, 480),
        ] {
            for size in 0..3 {
                let mut l = Layout {
                    size,
                    pos: [Some((0, 0)); NUM],
                    ..Layout::default()
                };
                l.arrange(w, h, true);
                for i in 0..NUM {
                    let (x, y, s, t) = l.absolute(i, w, h).unwrap();
                    assert!(x >= 0 && y >= 0 && x + s <= w && y + t <= h);
                    for j in 0..i {
                        let (a, b, c, d) = l.absolute(j, w, h).unwrap();
                        assert!(
                            x + s <= a || y + t <= b || a + c <= x || b + d <= y,
                            "{w} {h} {size} {i} {j} {l:?}"
                        )
                    }
                }
            }
        }
    }
    #[test]
    fn focus_stops_once() {
        let mut f = Focus::default();
        f.set(5);
        f.toggle(70);
        f.toggle(90);
        assert_eq!(f.left, 280);
        f.toggle(150);
        assert!(!f.tick(429));
        assert!(f.tick(430));
        assert!(!f.tick(432))
    }
    #[test]
    fn counters() {
        assert_eq!(
            memory("MemTotal: 125 kB\nMemAvailable: 45 kB"),
            Some((80, 125))
        );
        assert_eq!(cpu("cpu 10 5 1 220 9 2 3 0 5"), Some((250, 229)));
        assert_eq!(memory(""), None)
    }
}
