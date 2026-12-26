//! Large shell icons and the Launchpad-style application picker.
use super::*;
use image::{imageops, RgbaImage};
use std::{collections::HashMap, path::Path};
use Act::*;

pub const PER_PAGE: usize = 24;
pub const MAX_PINS: usize = 12;

/// A 256 px icon (premultiplied alpha) and its scaled copies.
pub struct Icon {
    source: RgbaImage,
    scaled: HashMap<u32, RgbaImage>,
}
impl Icon {
    pub fn sized(&mut self, n: u32) -> &RgbaImage {
        let source = &self.source;
        self.scaled
            .entry(n)
            .or_insert_with(|| imageops::resize(source, n, n, imageops::FilterType::CatmullRom))
    }
}

unsafe fn shell_image(path: &str) -> Option<RgbaImage> {
    use windows::{
        core::HSTRING,
        Win32::{Foundation::SIZE, UI::Shell::*},
    };
    let item: IShellItemImageFactory =
        SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
    let bitmap = item
        .GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_ICONONLY)
        .ok()?;
    let handle = bitmap.0 as HBITMAP;
    let mut info: BITMAP = zeroed();
    GetObjectW(handle, size_of::<BITMAP>() as i32, (&mut info as *mut BITMAP).cast());
    let (w, h) = (info.bmWidth, info.bmHeight.abs());
    let mut pixels = vec![0u8; (w * h * 4).max(0) as usize];
    let mut header: BITMAPINFO = zeroed();
    header.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    header.bmiHeader.biWidth = w;
    header.bmiHeader.biHeight = -h;
    header.bmiHeader.biPlanes = 1;
    header.bmiHeader.biBitCount = 32;
    let dc = CreateCompatibleDC(null_mut());
    let lines = GetDIBits(dc, handle, 0, h as u32, pixels.as_mut_ptr().cast(), &mut header, DIB_RGB_COLORS);
    DeleteDC(dc);
    DeleteObject(handle);
    if lines == 0 {
        return None;
    }
    // Old icons come without an alpha channel.
    let opaque = pixels.chunks_exact(4).all(|p| p[3] == 0);
    for p in pixels.chunks_exact_mut(4) {
        p.swap(0, 2);
        if opaque {
            p[3] = 255;
        }
    }
    RgbaImage::from_raw(w as u32, h as u32, pixels)
}

/// Runs on its own single-threaded COM apartment, as the shell expects.
pub fn load_all(paths: Vec<String>) -> std::thread::JoinHandle<Vec<Option<Icon>>> {
    std::thread::spawn(move || unsafe {
        use windows::Win32::System::Com::*;
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let icons = paths
            .iter()
            .map(|p| {
                shell_image(p).map(|source| Icon {
                    source,
                    scaled: HashMap::new(),
                })
            })
            .collect();
        if com.is_ok() {
            CoUninitialize();
        }
        icons
    })
}

fn scan(dir: &Path, depth: u8, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < 4 {
                scan(&path, depth + 1, out);
            }
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let low = name.to_lowercase();
            if !low.contains("uninstall") && !low.contains("удал") {
                out.push((name, path.to_string_lossy().to_string()));
            }
        }
    }
}

/// Start menu shortcuts, sorted by name.
fn installed() -> Vec<(String, String)> {
    let mut out = vec![];
    for root in ["ProgramData", "APPDATA"] {
        if let Some(dir) = std::env::var_os(root) {
            scan(&PathBuf::from(dir).join(r"Microsoft\Windows\Start Menu\Programs"), 0, &mut out);
        }
    }
    out.sort_by_key(|(name, _)| name.to_lowercase());
    out.dedup_by_key(|(name, _)| name.to_lowercase());
    out
}

#[derive(Default)]
pub struct Launchpad {
    pub open: bool,
    /// Opened from "pin": a click pins instead of launching.
    pub pick: bool,
    pub page: usize,
    pub apps: Vec<(String, String, Option<Icon>)>,
    job: Option<std::thread::JoinHandle<Vec<Option<Icon>>>>,
}
impl Launchpad {
    pub fn show(&mut self, pick: bool) {
        self.open = true;
        self.pick = pick;
        self.page = 0;
        // Rescan on every opening so new programs appear; keep loaded icons.
        if self.job.is_none() {
            let mut old: HashMap<String, Option<Icon>> =
                self.apps.drain(..).map(|(_, p, i)| (p, i)).collect();
            self.apps = installed()
                .into_iter()
                .map(|(n, p)| {
                    let icon = old.remove(&p).flatten();
                    (n, p, icon)
                })
                .collect();
            let missing = self.apps.iter().filter(|a| a.2.is_none()).map(|a| a.1.clone()).collect();
            self.job = Some(load_all(missing));
        }
    }
    /// True when icons have just arrived.
    pub fn poll(&mut self) -> bool {
        if !self.job.as_ref().is_some_and(|j| j.is_finished()) {
            return false;
        }
        if let Some(Ok(icons)) = self.job.take().map(|j| j.join()) {
            let slots = self.apps.iter_mut().filter(|a| a.2.is_none());
            for (app, icon) in slots.zip(icons) {
                app.2 = icon;
            }
        }
        true
    }
    pub fn pages(&self) -> usize {
        self.apps.len().div_ceil(PER_PAGE).max(1)
    }
    pub fn turn(&mut self, forward: bool) {
        let last = self.pages() - 1;
        self.page = if forward { (self.page + 1).min(last) } else { self.page.saturating_sub(1) };
    }
}

impl Desk {
    pub fn launchpad(&mut self, w: i32, h: i32) {
        self.hits.push(([0, 0, w, h], CloseLaunchpad));
        self.s.rect([0, 0, w, h], 0x171923, 0);
        let title = if self.pad.pick { "Выберите приложения для дока" } else { "Приложения" };
        self.s.label([0, 34, w, 36], title, 26, 0xffffff);
        self.s.label(
            [0, 72, w, 24],
            if self.pad.pick {
                "Нажмите, чтобы закрепить или открепить"
            } else {
                "Нажмите, чтобы открыть. Правая кнопка: закрепить в доке"
            },
            13,
            0x9da1b0,
        );
        let (cw, ch) = (((w - 160) / 6).min(190), ((h - 250) / 4).min(150));
        let left = (w - cw * 6) / 2;
        let first = self.pad.page * PER_PAGE;
        let size = (ch - 54).clamp(48, 84);
        for k in 0..PER_PAGE {
            let index = first + k;
            let Some((name, path, _)) = self.pad.apps.get(index) else {
                break;
            };
            let (name, pinned) = (name.clone(), self.c.pins.contains(path));
            let x = left + (k as i32 % 6) * cw;
            let y = 118 + (k as i32 / 6) * ch;
            let act = PickApp(index);
            self.hits.push(([x + 6, y, cw - 12, ch - 6], act));
            let over = self.hover == Some(act);
            if over {
                self.s.rect([x + 6, y, cw - 12, ch - 6], 0x2a2d3b, 18);
            }
            let n = if over { size + 8 } else { size };
            let r = [x + (cw - n) / 2, y + 10 - (n - size) / 2, n, n];
            match self.pad.apps[index].2.as_mut() {
                Some(icon) => self.s.image(r, icon),
                None => self.s.squircle(r, 0x4a5066, 0x333849),
            }
            if pinned {
                self.s.rect([r[0] + n - 16, r[1] - 4, 20, 20], 0x0a84ff, 10);
                self.s.glyph([r[0] + n - 16, r[1] - 4, 20, 20], '\u{E73E}', 11, 0xffffff);
            }
            self.s.text([x + 10, y + size + 18, cw - 20, 22], &name, 13, 0xf5f6fb, true, false);
        }
        let pages = self.pad.pages();
        let dots = (w - pages as i32 * 18) / 2;
        for p in 0..pages {
            let x = dots + p as i32 * 18;
            self.hits.push(([x, h - 104, 18, 18], Page(p)));
            let color = if p == self.pad.page { 0xffffff } else { 0x5b5f6e };
            self.s.rect([x + 5, h - 99, 8, 8], color, 4);
        }
        self.btn([w / 2 - 190, h - 68, 180, 36], "Другой файл…", Pin, false);
        self.btn([w / 2 + 10, h - 68, 180, 36], "Готово", CloseLaunchpad, true);
    }
    /// Pins or unpins one program.
    pub unsafe fn toggle_pin(&mut self, path: String) {
        if let Some(i) = self.c.pins.iter().position(|p| *p == path) {
            self.c.pins.remove(i);
        } else if self.c.pins.len() < MAX_PINS {
            self.c.pins.push(path);
        } else {
            self.status = format!("В доке уже {MAX_PINS} приложений");
            return;
        }
        self.icons();
    }
}
