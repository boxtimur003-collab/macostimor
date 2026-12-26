use super::*;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use Act::*;

pub const ROWS: usize = 12;
const W: u32 = 0xf5f6fb;
const SOFT: u32 = 0xb3b6c4;
const PLACES: [(&str, char); 7] = [
    ("Домой", '\u{e80f}'),
    ("Рабочий стол", '\u{e7f4}'),
    ("Загрузки", '\u{e896}'),
    ("Документы", '\u{e8a5}'),
    ("Изображения", '\u{e91b}'),
    ("Музыка", '\u{e8d6}'),
    ("Видео", '\u{e714}'),
];
fn place(i: usize) -> PathBuf {
    let id = [
        FOLDERID_Profile,
        FOLDERID_Desktop,
        FOLDERID_Downloads,
        FOLDERID_Documents,
        FOLDERID_Pictures,
        FOLDERID_Music,
        FOLDERID_Videos,
    ][i];
    unsafe {
        let mut p = null_mut();
        if SHGetKnownFolderPath(&id, 0, null_mut(), &mut p) >= 0 && !p.is_null() {
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            let path = PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
            CoTaskMemFree(p.cast());
            path
        } else {
            PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
        }
    }
}
pub struct Entry {
    path: PathBuf,
    name: String,
    kind: String,
    folder: bool,
    size: String,
}
fn list(root: &Path) -> std::io::Result<Vec<Entry>> {
    let mut entries = vec![];
    for e in fs::read_dir(root)?.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.file_attributes() & 6 != 0 {
            continue;
        }
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let folder = m.is_dir();
        let kind = if folder {
            "Папка".into()
        } else {
            path.extension()
                .and_then(|e| e.to_str())
                .unwrap_or("Файл")
                .to_uppercase()
        };
        let size = match m.len() {
            _ if folder => "—".into(),
            b if b >= 1048576 => format!("{:.1} МБ", b as f64 / 1048576.),
            b if b >= 1024 => format!("{} КБ", b.div_ceil(1024)),
            b => format!("{b} Б"),
        };
        entries.push(Entry {
            path,
            name,
            kind,
            folder,
            size,
        });
    }
    entries.sort_by_cached_key(|e| (!e.folder, e.name.to_lowercase()));
    Ok(entries)
}
#[derive(Default)]
pub struct Browser {
    pub open: bool,
    pub root: PathBuf,
    places: Vec<PathBuf>,
    prev: Vec<PathBuf>,
    next: Vec<PathBuf>,
    rows: Vec<usize>,
    all: Vec<Entry>,
    pub searching: bool,
    pub query: String,
    job: Option<std::thread::JoinHandle<std::io::Result<Vec<Entry>>>>,
    error: bool,
    pub selected: Option<usize>,
    scroll: usize,
}
impl Browser {
    pub fn demo(&mut self) {
        self.root = PathBuf::from(r"C:\Timor");
        self.all = list(&std::env::current_dir().unwrap()).unwrap_or_default();
        self.all
            .retain(|e| !e.name.ends_with(".png") && e.name != "target");
        self.filter();
        self.selected = Some(2);
    }
    pub fn filter(&mut self) {
        let q = self.query.to_lowercase();
        self.rows = self
            .all
            .iter()
            .enumerate()
            .filter(|(_, e)| q.is_empty() || e.name.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect();
        self.scroll = 0;
        self.selected = (!q.is_empty() && !self.rows.is_empty()).then_some(0);
    }
    pub fn input(&mut self, ch: char) {
        if ch == '\u{8}' {
            self.query.pop();
        } else if !ch.is_control() && self.query.chars().count() < 64 {
            self.query.push(ch);
        } else {
            return;
        }
        self.filter();
    }
    pub fn end_search(&mut self) {
        self.searching = false;
        self.query.clear();
        self.filter();
    }
    pub fn waiting(&self) -> bool {
        self.open && self.job.is_some()
    }
    pub fn poll(&mut self) -> bool {
        if !self.job.as_ref().is_some_and(|j| j.is_finished()) {
            return false;
        }
        match self.job.take().unwrap().join() {
            Ok(Ok(v)) => {
                self.all = v;
                self.filter();
            }
            _ => self.error = true,
        }
        true
    }
    pub fn scroll(&mut self, n: i32) {
        self.scroll =
            (self.scroll as i32 + n).clamp(0, self.rows.len().saturating_sub(ROWS) as i32) as usize;
    }
    pub fn select(&mut self, step: i32) {
        if self.rows.is_empty() {
            return;
        }
        let at = self
            .selected
            .map(|n| (n as i32 + step).clamp(0, self.rows.len() as i32 - 1) as usize)
            .unwrap_or(self.scroll);
        self.selected = Some(at);
        self.scroll = self.scroll.min(at).max((at + 1).saturating_sub(ROWS));
    }
    fn visit(&mut self, p: PathBuf, record: bool) {
        if record && self.root != p && !self.root.as_os_str().is_empty() {
            self.prev.push(self.root.clone());
            self.next.clear();
        }
        self.root = p.clone();
        self.selected = None;
        self.all.clear();
        self.end_search();
        self.scroll = 0;
        self.error = false;
        self.job = Some(std::thread::spawn(move || list(&p)));
    }
    pub unsafe fn command(&mut self, a: Act) {
        self.open = true;
        if self.places.is_empty() {
            self.places = (0..7).map(place).collect();
        }
        match a {
            Navigate(5) => self.searching = true,
            Navigate(6) => self.end_search(),
            Folder(i) => self.visit(self.places[i].clone(), true),
            Navigate(-1) => {
                if let Some(p) = self.prev.pop() {
                    self.next.push(self.root.clone());
                    self.visit(p, false);
                }
            }
            Navigate(1) => {
                if let Some(p) = self.next.pop() {
                    self.prev.push(self.root.clone());
                    self.visit(p, false);
                }
            }
            Navigate(2) => {
                if let Some(p) = self.root.parent() {
                    self.visit(p.to_owned(), true);
                }
            }
            Navigate(3) => launch(&self.root.to_string_lossy()),
            Navigate(4) => self.visit(self.root.clone(), false),
            File(i) => self.selected = Some(i),
            OpenFile => {
                if let Some(e) = self
                    .selected
                    .and_then(|i| self.rows.get(i))
                    .and_then(|&i| self.all.get(i))
                {
                    if e.folder {
                        self.visit(e.path.clone(), true)
                    } else {
                        launch(&e.path.to_string_lossy())
                    }
                }
            }
            _ => {
                if self.root.as_os_str().is_empty() {
                    self.visit(self.places[0].clone(), true);
                }
            }
        }
    }
}
impl Desk {
    pub fn files_body(&mut self, x: i32, y: i32) {
        let f = &self.shell.files;
        let current = f.places.iter().position(|p| p == &f.root);
        let title = current.map(|i| PLACES[i].0).unwrap_or_else(|| {
            f.root
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Диск")
        });
        self.s.text(
            [x + 20, y + 65, 166, 24],
            "Избранное",
            12,
            SOFT,
            false,
            true,
        );
        for (i, (name, glyph)) in PLACES.iter().enumerate() {
            let r = [x + 10, y + 96 + i as i32 * 36, 177, 32];
            let a = Folder(i);
            let active = current == Some(i);
            if active || self.hover == Some(a) {
                self.s.rect(r, if active { 0x147bee } else { 0x464955 }, 8);
            }
            self.hits.push((r, a));
            self.s.glyph(
                [x + 17, r[1], 28, 32],
                *glyph,
                16,
                if active { W } else { 0x67bcff },
            );
            self.s
                .text([x + 50, r[1], 131, 32], name, 14, W, false, false);
        }
        for (i, (label, a)) in [("Проводник", Navigate(3)), ("Корзина", Bin)]
            .iter()
            .enumerate()
        {
            let r = [x + 10, y + 385 + i as i32 * 36, 177, 32];
            self.hits.push((r, *a));
            if self.hover == Some(*a) {
                self.s.rect(r, 0x474958, 8);
            }
            self.s.glyph(
                [x + 17, r[1], 28, 32],
                if i == 0 { '\u{e8b7}' } else { '\u{e74d}' },
                16,
                0x67bcff,
            );
            self.s
                .text([x + 50, r[1], 131, 32], label, 14, W, false, false);
        }
        self.s
            .text([x + 20, y + 357, 166, 24], "Windows", 12, SOFT, false, true);
        for (ix, code, n, enabled) in [
            (0, '\u{e76b}', -1, !f.prev.is_empty()),
            (1, '\u{e76c}', 1, !f.next.is_empty()),
            (2, '\u{e74a}', 2, f.root.parent().is_some()),
            (17, '\u{e72c}', 4, true),
        ] {
            let r = [x + 214 + ix * 32, y + 13, 30, 30];
            if enabled {
                self.hits.push((r, Navigate(n)));
                if self.hover == Some(Navigate(n)) {
                    self.s.rect(r, 0x434552, 7);
                }
            }
            self.s
                .glyph(r, code, 14, if enabled { W } else { 0x666875 });
        }
        self.s
            .text([x + 321, y + 9, 202, 37], title, 18, W, false, true);
        let search = [x + 536, y + 13, 211, 30];
        self.s.rect(
            search,
            if f.searching && self.shell.top == 1 {
                0x3192ff
            } else {
                0x51515b
            },
            10,
        );
        self.s.rect([x + 538, y + 15, 207, 26], 0x38383e, 8);
        self.hits.push((search, Navigate(5)));
        self.s
            .glyph([x + 539, y + 13, 30, 30], '\u{e721}', 14, SOFT);
        self.s.text(
            [x + 570, y + 13, 146, 30],
            if f.query.is_empty() {
                if f.searching {
                    "Введите имя…"
                } else {
                    "Поиск в папке"
                }
            } else {
                &f.query
            },
            13,
            if f.query.is_empty() { SOFT } else { W },
            false,
            false,
        );
        if f.searching {
            self.s.label([x + 716, y + 13, 28, 30], "×", 17, SOFT);
            self.hits.push(([x + 716, y + 13, 28, 30], Navigate(6)));
        }
        for (dx, label) in [(228, "Имя"), (550, "Тип"), (688, "Размер")] {
            self.s
                .text([x + dx, y + 58, 111, 30], label, 12, SOFT, false, true);
        }
        self.s.rect([x + 198, y + 89, 613, 1], 0x43434c, 0);
        let msg = if f.job.is_some() {
            "Загрузка…"
        } else if f.error {
            "Не удалось прочитать папку"
        } else if !f.query.is_empty() {
            "Ничего не найдено"
        } else {
            "Папка пуста"
        };
        if f.rows.is_empty() {
            self.s.label([x + 209, y + 230, 591, 80], msg, 17, SOFT);
        }
        for (j, &index) in f.rows.iter().skip(f.scroll).take(ROWS).enumerate() {
            let e = &f.all[index];
            let i = j + f.scroll;
            let r = [x + 209, y + 94 + j as i32 * 33, 589, 32];
            self.hits.push((r, File(i)));
            let active = f.selected == Some(i);
            let color = if active { W } else { SOFT };
            if active || self.hover == Some(File(i)) || j % 2 == 0 {
                self.s.rect(
                    r,
                    if active {
                        0x1675dc
                    } else if self.hover == Some(File(i)) {
                        0x40414b
                    } else {
                        0x303036
                    },
                    6,
                );
            }
            if e.folder {
                self.s.rect([x + 222, r[1] + 8, 10, 6], 0x89e2ff, 2);
                self.s.rect([x + 222, r[1] + 10, 21, 15], 0x4ab8ff, 3);
                self.s.rect([x + 223, r[1] + 11, 19, 3], 0x8cddff, 1);
            } else {
                self.s.glyph([x + 217, r[1], 30, 32], '\u{e8a5}', 16, W);
            }
            self.s
                .text([x + 252, r[1], 277, 32], &e.name, 14, W, false, false);
            self.s
                .text([x + 550, r[1], 115, 32], &e.kind, 13, color, false, false);
            self.s
                .text([x + 688, r[1], 102, 32], &e.size, 13, color, false, false);
        }
        if f.rows.len() > ROWS {
            let n = (396 * ROWS / f.rows.len()).max(24);
            let top = (396 - n) * f.scroll / (f.rows.len() - ROWS);
            self.s
                .rect([x + 801, y + 94 + top as i32, 5, n as i32], 0x797982, 3);
        }
        self.s.rect([x + 198, y + 498, 613, 1], 0x43434c, 0);
        self.s.text(
            [x + 223, y + 501, 552, 27],
            &f.root.to_string_lossy(),
            12,
            SOFT,
            false,
            false,
        );
        self.s.text(
            [x + 223, y + 522, 410, 26],
            &format!("{} из {} объектов", f.rows.len(), f.all.len()),
            12,
            SOFT,
            false,
            false,
        );
        if f.selected.is_some() {
            self.btn([x + 680, y + 516, 110, 30], "Открыть", OpenFile, true);
        }
    }
}
