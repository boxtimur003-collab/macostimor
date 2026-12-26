#![windows_subsystem = "windows"]
use std::{
    fs,
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr::{null, null_mut},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::*, SystemInformation::*},
    UI::{
        Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*,
        WindowsAndMessaging::*,
    },
};
mod art;
mod chrome;
mod draw;
mod extras;
mod files;
mod icons;
mod media;
mod online;
mod panels;
mod prism;
mod shell;
mod studio;
mod tray;
mod ui;
mod updates;
mod words;
use draw::*;
use media::*;
use serde::{Deserialize, Serialize};
type R = [i32; 4];
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn contains([x, y, w, h]: R, a: i32, b: i32) -> bool {
    a >= x && a < x + w && b >= y && b < y + h
}
const THEMES: [u32; 19] = [
    0xff4a45, 0x52e6c6, 0xb38cff, 0xffac54, 0x86c8ff, 0xe3fa8a, 0xff93c0, 0x7d8cff, 0x00c5ff,
    0xe3e6ee, 0xf47640, 0x8adec0, 0xa9d4ff, 0xe9ba84, 0xeb61ff, 0x00d196, 0xffdd52, 0x90ee78,
    0xc0ad99,
];
const SCENES: [&str; 12] = [
    "Орбита",
    "Волны",
    "Фосфор",
    "Кольца",
    "Звёзды",
    "Снег",
    "Галактика",
    "Пульс",
    "Спектр",
    "Лента",
    "Сигнал",
    "Тишина",
];
const NAMES: [&str; 6] = ["Память", "Фокус", "Музыка", "Часы", "Пиксель", "Заметка"];
const DIMS: [(i32, i32); 6] = [
    (168, 186),
    (168, 186),
    (346, 190),
    (174, 184),
    (365, 222),
    (346, 146),
];
#[derive(Clone, Serialize, Deserialize)]
struct Profile {
    color: usize,
    scene: usize,
    cards: [[i32; 3]; 6],
    wall: String,
    #[serde(default)]
    prism: bool,
    #[serde(default)]
    custom: extras::Custom,
}
impl Profile {
    fn new(i: usize) -> Self {
        let mut p = Self {
            color: [4, 1, 2, 4, 3][i],
            scene: [11, 5, 11, 1, 4][i],
            wall: String::new(),
            prism: i == 0,
            custom: Default::default(),
            cards: [
                [24, 84, 1],
                [202, 84, 1],
                [24, 280, 1],
                [-24, 84, 0],
                [-24, 353, 0],
                [24, 481, 0],
            ],
        };
        if i == 1 || i == 3 {
            p.cards[3][2] = 1;
            p.cards[4][2] = 1;
        }
        if i == 2 {
            p.cards[0][2] = 0;
            p.cards[1][2] = 0;
            p.cards[2][1] = 84;
            p.cards[5] = [24, 285, 1];
        }
        if i == 4 {
            p.cards[0][2] = 0;
            p.cards[1][2] = 0;
            p.cards[2][1] = 84;
            p.cards[4] = [-24, 84, 1];
        }
        p
    }
}
#[derive(Serialize, Deserialize)]
struct Config {
    profiles: [Profile; 5],
    current: usize,
    fps: u32,
    pins: Vec<String>,
    note: String,
    #[serde(default)]
    gains: [i8; 10],
    #[serde(default)]
    online: bool,
    #[serde(default)]
    dock_size: u8,
    #[serde(default)]
    plain: bool,
    #[serde(default)]
    solid: bool,
    #[serde(default)]
    dim: u8,
    #[serde(default)]
    style: u8,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            profiles: std::array::from_fn(Profile::new),
            current: 0,
            fps: 12,
            pins: vec![],
            note: "".into(),
            gains: [0; 10],
            online: false,
            dock_size: 1,
            plain: false,
            solid: false,
            dim: 1,
            style: 0,
        }
    }
}
fn path() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Timor")
}
fn load() -> Config {
    let dir = path();
    if let Ok(bytes) = fs::read(dir.join("desktop.json")) {
        if let Some(c) = decode_config(&bytes) {
            return c;
        }
    }
    load_legacy()
}
fn decode_config(bytes: &[u8]) -> Option<Config> {
    if let Ok(mut c) = serde_json::from_slice::<Config>(bytes) {
        c.current %= 5;
        c.fps = c.fps.min(30);
        for g in &mut c.gains {
            *g = (*g).clamp(-9, 9);
        }
        c.pins.truncate(icons::MAX_PINS);
        for p in &mut c.profiles {
            p.color %= 19;
            p.scene %= 12;
        }
        return Some(c);
    }
    None
}
fn load_legacy() -> Config {
    let dir = path();
    let mut c = Config::default();
    for name in ["TimorDesk.ini", "OrbitDesk.ini"] {
        if let Ok(s) = fs::read_to_string(dir.with_file_name(name)) {
            for l in s.lines() {
                if let Some((key, v)) = l.split_once('=') {
                    let p = &mut c.profiles[0];
                    match key {
                        "theme" => p.color = v.parse::<usize>().unwrap_or_default() % 6,
                        "mode" => {
                            p.scene = match v {
                                "1" => 1,
                                "2" => 11,
                                _ => 0,
                            }
                        }
                        "image" if p.scene == 11 => p.wall = v.to_owned(),
                        "pins" => {
                            c.pins = v
                                .split('|')
                                .filter(|s| !s.is_empty())
                                .take(icons::MAX_PINS)
                                .map(str::to_string)
                                .collect()
                        }
                        "note" => {
                            let mut b = Vec::new();
                            let (mut bits, mut acc) = (0, 0u32);
                            for ch in v.bytes() {
                                if let Some(n)=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().position(|&x|x==ch){acc=acc<<6|n as u32;bits+=6;if bits>=8{bits-=8;b.push((acc>>bits)as u8);}}
                            }
                            c.note = String::from_utf8_lossy(&b).to_string();
                        }
                        _ => {
                            if let Some(i) = ["Память", "Фокус", "Плеер", "Часы", "Заметки"]
                                .iter()
                                .position(|&x| x == key)
                            {
                                let ar: Vec<i32> =
                                    v.split(',').filter_map(|s| s.parse().ok()).collect();
                                if ar.len() == 3 {
                                    p.cards[if i == 4 { 5 } else { i }].copy_from_slice(&ar);
                                }
                            }
                        }
                    }
                }
            }
            break;
        }
    }
    c
}
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Menu(usize),
    Month(i32),
    Prism,
    Dismiss,
    Files,
    Folder(usize),
    Navigate(i32),
    File(usize),
    OpenFile,
    MoveWindow(usize),
    CloseWin(usize),
    MiniWin(usize),
    ZoomWin(usize),
    Settings,
    Island,
    Quit,
    Profile(usize),
    Color(usize),
    Scene(usize),
    Toggle(usize),
    Fps,
    Wall,
    Pin,
    User(usize),
    App(usize),
    Key(u8),
    Focus(u64),
    Drag(usize),
    Music,
    Lrc,
    Note,
    Reset,
    Clock,
    Startup,
    Maintenance(u8),
    Quick(usize),
    Bin,
    DockSize(u8),
    Plain,
    Solid,
    Dim(u8),
    Style(u8),
    Seek,
    EqSlide(usize),
    Tab(u8),

    Preset(usize),
    Online,
    CustomChange(usize),
    Minimize,
    Apps,
    CloseLaunchpad,
    PickApp(usize),
    Page(usize),
    Noop,
}
struct Desk {
    shell: chrome::Shell,
    center: updates::Center,
    tab: u8,
    quick: Vec<(String, String, Option<icons::Icon>)>,
    pad: icons::Launchpad,
    thumbs: Vec<Vec<u32>>,
    history: [u8; 36],
    still: Vec<(u32, i32, i32, Vec<u32>)>,
    last_peak: Instant,
    eq_drag: Option<usize>,
    low: bool,
    paused_video: bool,
    hidden_at: Option<Instant>,
    video: Option<video::Video>,
    player: Option<player::Player>,
    finder: words::Finder,
    battery: u8,
    ac: bool,
    stamp: u64,
    vid_time: Instant,

    cached: Vec<(usize, Vec<u32>)>,
    s: Surface,
    c: Config,
    hits: Vec<(R, Act)>,
    open: bool,
    island: bool,
    clock: bool,
    drag: Option<(usize, i32, i32)>,
    phase: f32,
    deadline: Option<Instant>,
    remaining: u64,
    total: u64,
    ram: u32,
    gb: f64,
    now: SYSTEMTIME,
    audio: Audio,
    track: Track,
    levels: [f32; 60],
    words: Vec<(u32, String)>,
    photo: Vec<u32>,
    icons: Vec<Option<icons::Icon>>,
    hover: Option<Act>,
    local: String,
    hidden: bool,
    autostart: bool,
    status: String,
}
impl Desk {
    unsafe fn new(w: i32, h: i32, c: Config) -> Self {
        let mut d = Self {
            shell: Default::default(),
            center: Default::default(),
            tab: 0,
            quick: shell::shortcuts(),
            pad: Default::default(),
            thumbs: vec![],
            history: [0; 36],
            still: vec![],
            last_peak: Instant::now() - Duration::from_secs(2),
            eq_drag: None,
            low: false,
            paused_video: false,
            hidden_at: None,
            video: None,
            player: None,
            finder: Default::default(),
            battery: 255,
            ac: true,
            stamp: 0,
            vid_time: Instant::now(),
            cached: vec![],
            s: Surface::new(w, h),
            c,
            hits: vec![],
            open: false,
            island: false,
            clock: false,
            drag: None,
            phase: 0.,
            deadline: None,
            remaining: 1500,
            total: 1500,
            ram: 0,
            gb: 0.,
            now: zeroed(),
            audio: Audio::new(),
            track: Track::default(),
            levels: [0.; 60],
            words: vec![],
            photo: vec![],
            icons: vec![],
            hover: None,
            local: String::new(),
            hidden: false,
            autostart: startup(None),
            status: String::new(),
        };
        d.wallpaper();
        d.icons();
        d.refresh();
        d
    }
    fn profile(&self) -> &Profile {
        &self.c.profiles[self.c.current]
    }
    fn edit(&mut self) -> &mut Profile {
        &mut self.c.profiles[self.c.current]
    }
    fn write_config(&self) -> std::io::Result<()> {
        let f = path().join("desktop.json");
        let bytes = serde_json::to_vec_pretty(&self.c)?;
        if let Ok(old) = fs::read(&f) {
            if old == bytes {
                return Ok(());
            }
            if serde_json::from_slice::<Config>(&old).is_err() {
                return Err(std::io::Error::other(
                    "Файл настроек не распознан. Оригинал сохранён.",
                ));
            }
            updates::atomic(&path().join("desktop.previous.json"), &old)?;
        }
        updates::atomic(&f, &bytes)
    }
    fn save(&self) {
        if let Err(e) = self.write_config() {
            unsafe {
                MessageBoxW(
                    null_mut(),
                    wide(&e.to_string()).as_ptr(),
                    wide("Timor • Ошибка сохранения").as_ptr(),
                    MB_OK | MB_ICONWARNING,
                );
            }
        }
    }
    fn wallpaper(&mut self) {
        self.photo = vec![];
        self.video = None;
        self.paused_video = false;
        let f = &self.profile().wall;
        if f.is_empty() {
            if self.profile().prism && self.profile().scene == 11 {
                self.photo = prism::wallpaper(self.s.w, self.s.h);
            } else if self.c.current != 0 {
                self.photo = art::sky(self.c.current, self.s.w, self.s.h);
            }
            return;
        }
        if extras::movie(f) {
            self.video = Some(video::Video::new(f.clone()));
            return;
        }
        let (w, h) = (self.s.w as u32, self.s.h as u32);
        if let Ok(img) = image::open(f) {
            self.photo = img
                .resize_to_fill(w, h, image::imageops::FilterType::Triangle)
                .into_rgb8()
                .pixels()
                .map(|p| mix(0, u32::from_be_bytes([0, p[0], p[1], p[2]]), 0.78))
                .collect();
        } else {
            self.status = "Не удалось открыть фон".into();
        }
    }
    unsafe fn icons(&mut self) {
        self.icons = icons::load_all(self.c.pins.clone())
            .join()
            .unwrap_or_default();
        self.icons.resize_with(self.c.pins.len(), || None);
    }
    unsafe fn refresh(&mut self) {
        let mut power: windows_sys::Win32::System::Power::SYSTEM_POWER_STATUS = zeroed();
        if windows_sys::Win32::System::Power::GetSystemPowerStatus(&mut power) != 0 {
            self.ac = power.ACLineStatus != 0;
            self.battery = power.BatteryLifePercent;
        }
        GetLocalTime(&mut self.now);
        let mut m: MEMORYSTATUSEX = zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as _;
        if GlobalMemoryStatusEx(&mut m) != 0 {
            self.low = m.ullAvailPhys < 1_073_741_824;
            self.ram = m.dwMemoryLoad;
            if self.history[0] == 0 {
                self.history.fill(self.ram as u8);
            }
            self.history.rotate_left(1);
            self.history[35] = self.ram as u8;
            self.gb = m.ullTotalPhys as f64 / 1073741824.;
        }
        if let Some(end) = self.deadline {
            self.remaining = end
                .saturating_duration_since(Instant::now())
                .as_secs_f64()
                .ceil() as u64;
            if self.remaining == 0 {
                self.deadline = None;
                std::thread::spawn(|| {
                    let _ = windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                        null_mut(),
                        wide("Время вышло").as_ptr(),
                        wide("Timor • Фокус").as_ptr(),
                        MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND | MB_TOPMOST,
                    );
                });
            }
        }
        if !self.hidden {
            if self.profile().cards[5][2] != 0 {
                if let Ok(txt) = fs::read_to_string(path().join("note.txt")) {
                    self.c.note = txt;
                }
            }
            if self.local.is_empty() {
                let t = self.audio.info.lock().unwrap().clone();
                if self.track.name != t.name || self.track.artist != t.artist {
                    self.finder.reset();
                    self.words.clear();
                }
                self.track = t;
            } else {
                if let Some(p) = &self.player {
                    self.track.seconds = p.seconds();
                    if self.track.seconds >= self.track.duration - 0.04 {
                        self.track.playing = false;
                    }
                } else {
                    self.track.seconds = mc("status timoraudio position")
                        .parse::<f64>()
                        .unwrap_or(0.)
                        / 1000.;
                    self.track.playing = mc("status timoraudio mode") == "playing";
                }
            }
            self.finder
                .poll(&self.track, &self.local, self.c.online, &mut self.words);
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            (
                self.ram,
                self.now.wMinute,
                self.now.wHour,
                self.battery,
                self.remaining,
                self.track.playing,
                &self.track.name,
                &self.track.artist,
                self.track.seconds as u64,
                &self.c.note,
                self.words.len(),
            )
                .hash(&mut hasher);
            let stamp = hasher.finish();
            if self.stamp != stamp {
                self.stamp = stamp;
                self.cached.clear();
            }
        }
    }
    fn hit(&self, x: i32, y: i32) -> Option<Act> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| contains(*r, x, y))
            .map(|(_, a)| *a)
    }
    unsafe fn action(&mut self, hw: HWND, a: Act, right: bool) {
        use Act::*;
        self.status.clear();
        let old_menu = self.shell.menu.take();
        if old_menu == Some(5) && matches!(a, Key(_) | Focus(_) | Noop) {
            self.shell.menu = Some(5);
        }
        if old_menu == Some(6) && a == Noop {
            self.shell.menu = Some(6);
        }
        if !matches!(a, Island | Key(_) | Music | Lrc | Seek | Noop) {
            self.island = false;
        }
        match a {
            Dismiss | MoveWindow(_) => return,
            Menu(i) => {
                if i == 6 {
                    self.shell.month = 0;
                }
                if old_menu != Some(i) {
                    self.shell.menu = Some(i);
                }
            }
            Month(delta) => {
                self.shell.month = if delta == 0 {
                    0
                } else {
                    (self.shell.month + delta).clamp(-1200, 1200)
                };
                self.shell.menu = Some(6);
            }
            Prism => {
                if (!self.profile().wall.is_empty()
                    || self.profile().scene != 11
                    || !self.profile().prism)
                    && self.checkpoint().is_err()
                {
                    self.status = "Не удалось сохранить копию. Фон оставлен без изменений.".into();
                    self.open = true;
                    self.tab = 8;
                    self.shell.top = 0;
                    return;
                }
                self.edit().wall.clear();
                self.edit().scene = 11;
                self.edit().prism = true;
                self.wallpaper();
                self.save();
            }
            MiniWin(i) => self.close_window(i, true),
            CloseWin(i) => self.close_window(i, false),
            ZoomWin(i) => {
                self.shell.top = i;
                self.shell.large[i] = !self.shell.large[i];
            }
            Files | Folder(_) | Navigate(_) | File(_) | OpenFile => {
                self.shell.top = 1;
                self.shell.minimized[1] = false;
                self.shell.files.command(a);
            }
            Quick(i) => launch(&self.quick[i].1),
            Bin => launch("shell:RecycleBinFolder"),
            DockSize(i) => self.c.dock_size = i,
            Plain => self.c.plain = !self.c.plain,
            Solid => self.c.solid = !self.c.solid,
            Dim(n) => self.c.dim = n,
            Style(n) => self.c.style = n,
            EqSlide(_) | Seek | Noop => return,
            Minimize => {
                ShowWindow(hw, SW_MINIMIZE);
                return;
            }
            Tab(n) => {
                self.open = true;
                self.shell.top = 0;
                self.shell.minimized[0] = false;
                self.tab = n;
                if n == 8 {
                    self.center.refresh();
                }
            }
            Maintenance(n) => {
                self.status = self.maintenance(hw, n).unwrap_or_else(|e| e.to_string());
                self.center.refresh();
            }
            Online => {
                self.c.online = !self.c.online;
                self.finder.reset();
            }
            CustomChange(i) => self.edit().custom.change(i),
            Preset(i) => {
                self.c.gains = studio::PRESETS[i];
                if let Some(p) = &self.player {
                    let _ = p.adjust(self.c.gains);
                }
            }
            Settings => {
                self.open = true;
                self.shell.top = 0;
                self.shell.minimized[0] = false;
                self.island = false;
            }
            Island => {
                self.island = !self.island;
            }
            Clock => {
                self.clock = !self.clock;
                self.island = false;
            }
            Quit => {
                PostQuitMessage(0);
                return;
            }
            Profile(i) => {
                self.c.current = i;
                self.wallpaper();
            }
            Color(i) => self.edit().color = i,
            Scene(i) => {
                self.edit().scene = i;
                if self.c.current == 0 && i == 11 {
                    self.edit().prism = true;
                }
                if self.profile().wall.is_empty() && (self.c.current == 0 || self.profile().prism) {
                    self.wallpaper();
                }
            }
            Toggle(i) => self.edit().cards[i][2] ^= 1,
            Fps => {
                self.c.fps = match self.c.fps {
                    0 => 10,
                    10 => 12,
                    12 => 15,
                    15 => 24,
                    24 => 30,
                    _ => 0,
                }
            }
            Wall => {
                if right {
                    self.edit().wall.clear();
                    self.wallpaper();
                } else if let Some(f) = choose(
                    hw,
                    "Обои и видео\0*.png;*.jpg;*.jpeg;*.bmp;*.mp4;*.wmv;*.m4v\0",
                ) {
                    if extras::movie(&f) {
                        self.edit().scene = 11;
                    }
                    self.edit().wall = f;
                    self.wallpaper();
                }
            }
            Apps => self.pad.show(false),
            CloseLaunchpad => self.pad.open = false,
            Page(n) => self.pad.page = n,
            PickApp(i) => {
                let Some(path) = self.pad.apps.get(i).map(|a| a.1.clone()) else {
                    return;
                };
                if right || self.pad.pick {
                    self.toggle_pin(path);
                    self.save();
                } else {
                    self.pad.open = false;
                    launch(&path);
                }
            }
            Pin => {
                if !self.pad.open {
                    self.open = false;
                    self.pad.show(true);
                } else if let Some(f) = choose(hw, "Программы\0*.exe;*.lnk\0") {
                    if !self.c.pins.contains(&f) {
                        self.toggle_pin(f);
                    }
                }
            }
            User(i) => {
                if right {
                    self.c.pins.remove(i);
                    self.icons();
                } else {
                    launch(&self.c.pins[i]);
                }
            }
            App(i) => launch(
                [
                    "explorer.exe",
                    "https://www.google.com/",
                    "notepad.exe",
                    "calc.exe",
                    "ms-settings:",
                ][i],
            ),
            Key(k) => {
                if k == 179 && !self.local.is_empty() {
                    if let Some(p) = &self.player {
                        let _ = p.play(!self.track.playing);
                    } else if self.track.playing {
                        mc("pause timoraudio");
                    } else {
                        if self.track.seconds >= self.track.duration - 0.1 {
                            mc("seek timoraudio to start");
                        }
                        mc("play timoraudio");
                    }
                    self.track.playing = !self.track.playing;
                } else {
                    keybd_event(k, 0, 0, 0);
                    keybd_event(k, 0, KEYEVENTF_KEYUP, 0);
                }
            }
            Focus(n) => {
                if n != 0 {
                    self.deadline = None;
                    self.total = n * 60;
                    self.remaining = self.total;
                } else if self.deadline.is_some() {
                    self.deadline = None;
                } else {
                    if self.remaining == 0 {
                        self.remaining = self.total;
                    }
                    self.deadline = Some(Instant::now() + Duration::from_secs(self.remaining));
                }
            }
            Reset => {
                let i = self.c.current;
                self.c.profiles[i] = crate::Profile::new(i);
                self.wallpaper();
            }
            Drag(_) => {}
            Music => {
                if !self.local.is_empty() {
                    self.player = None;
                    mc("close timoraudio");
                    self.finder.reset();
                    self.local.clear();
                    self.track = Track::default();
                    self.words.clear();
                } else if let Some(f) = choose(hw, "Музыка\0*.mp3;*.wav\0") {
                    self.finder.reset();
                    self.player = player::Player::open(&f, self.c.gains)
                        .ok()
                        .filter(|p| p.duration() > 0. && p.play(true).is_ok());
                    let duration = if let Some(p) = &self.player {
                        p.duration()
                    } else {
                        mc(&format!("open \"{}\" alias timoraudio", f));
                        mc("set timoraudio time format milliseconds");
                        mc("status timoraudio length").parse::<f64>().unwrap_or(0.) / 1000.
                    };
                    if duration > 0. {
                        self.local = f.clone();
                        self.track = Track {
                            name: PathBuf::from(&f)
                                .file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string(),
                            artist: "Локальный файл".into(),
                            pic: None,
                            duration,
                            playing: true,
                            seconds: 0.,
                        };
                        self.words = lyrics(
                            &fs::read_to_string(PathBuf::from(&f).with_extension("lrc"))
                                .unwrap_or_default(),
                        );
                        if self.player.is_none() {
                            mc("play timoraudio");
                        }
                    } else {
                        mc("close timoraudio");
                        self.status = "Формат недоступен".into();
                    }
                }
            }
            Lrc => {
                if let Some(f) = choose(hw, "Текст песни\0*.lrc\0") {
                    self.words = lyrics(&fs::read_to_string(f).unwrap_or_default());
                }
            }
            Note => {
                let _ = fs::create_dir_all(path());
                let f = path().join("note.txt");
                if !f.exists() {
                    let _ = fs::write(&f, &self.c.note);
                }
                launch(&f.to_string_lossy());
            }
            Startup => {
                self.autostart = startup(Some(!self.autostart));
            }
        }
        if matches!(
            a,
            Profile(_)
                | Preset(_)
                | Color(_)
                | CustomChange(_)
                | Wall
                | Scene(_)
                | Toggle(_)
                | Fps
                | Pin
                | User(_)
                | Reset
                | Online
                | Plain
                | Solid
                | DockSize(_)
                | Dim(_)
                | Style(_)
        ) {
            self.save();
        }
    }
}
#[link(name = "winmm")]
extern "system" {
    fn mciSendStringW(cmd: *const u16, buf: *mut u16, n: u32, w: HWND) -> u32;
}
unsafe fn mc(s: &str) -> String {
    let mut b = [0; 160];
    mciSendStringW(wide(s).as_ptr(), b.as_mut_ptr(), 160, null_mut());
    utf(&b)
}
fn utf(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(b.len())])
}
unsafe fn launch(path: &str) {
    ShellExecuteW(
        null_mut(),
        null(),
        wide(path).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    );
}
unsafe fn choose(hw: HWND, filter: &str) -> Option<String> {
    let mut b = vec![0u16; 32768];
    let mut op: OPENFILENAMEW = zeroed();
    let f = wide(filter);
    op.lStructSize = size_of::<OPENFILENAMEW>() as _;
    op.hwndOwner = hw;
    op.lpstrFile = b.as_mut_ptr();
    op.nMaxFile = b.len() as _;
    op.lpstrFilter = f.as_ptr();
    op.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR;
    (GetOpenFileNameW(&mut op) != 0).then(|| utf(&b))
}
unsafe fn cloaked(w: HWND) -> bool {
    let mut v = 0u32;
    DwmGetWindowAttribute(w, DWMWA_CLOAKED as _, (&mut v as *mut u32).cast(), 4);
    v != 0
}
unsafe fn startup(set: Option<bool>) -> bool {
    use windows_sys::Win32::System::Registry::*;
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let name = wide("TimorDesktop");
    if let Some(enable) = set {
        if enable {
            if let Ok(p) = std::env::current_exe() {
                let cmd = wide(&format!("\"{}\"", p.display()));
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    cmd.as_ptr().cast(),
                    (cmd.len() * 2) as _,
                );
            }
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
    RegGetValueW(
        HKEY_CURRENT_USER,
        key.as_ptr(),
        name.as_ptr(),
        RRF_RT_REG_SZ,
        null_mut(),
        null_mut(),
        null_mut(),
    ) == 0
}
/// Whole monitor the window is on: the app is full screen.
unsafe fn screen(hw: HWND) -> RECT {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromWindow(hw, MONITOR_DEFAULTTOPRIMARY), &mut info);
    info.rcMonitor
}
unsafe fn is_desktop(win: HWND) -> bool {
    if win == GetShellWindow() || win.is_null() {
        return true;
    }
    let mut b = [0; 64];
    GetClassNameW(win, b.as_mut_ptr(), 64);
    matches!(utf(&b).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
}
unsafe fn covered(win: HWND, r: RECT) -> bool {
    if win.is_null()
        || IsIconic(win) != 0
        || IsWindowVisible(win) == 0
        || is_desktop(win)
        || cloaked(win)
    {
        return false;
    }
    let mut f: RECT = zeroed();
    GetWindowRect(win, &mut f) != 0
        && f.left <= r.left + 2
        && f.top <= r.top + 2
        && f.right >= r.right - 2
        && f.bottom >= r.bottom - 2
}
unsafe extern "system" fn proc(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE | WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(hw, &mut ps);
            let s = GetWindowLongPtrW(hw, GWLP_USERDATA) as *const Surface;
            if !s.is_null() {
                BitBlt(dc, 0, 0, (*s).w, (*s).h, (*s).dc, 0, 0, SRCCOPY);
            }
            EndPaint(hw, &ps);
            0
        }
        _ => DefWindowProcW(hw, msg, wp, lp),
    }
}
// Fixed stage names and OS error codes only: never record settings, filenames,
// command-line values, account data or media. No config/autorun writes here.
fn startup_status(stage: &str, code: Option<u32>) {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let dir = PathBuf::from(local).join("Timor");
        if fs::create_dir_all(&dir).is_ok() {
            let code = code.map_or_else(|| "-".to_owned(), |v| v.to_string());
            let log = dir.join("startup.log");
            let ordinary = fs::symlink_metadata(&log).map_or_else(
                |e| e.kind() == std::io::ErrorKind::NotFound,
                |m| m.is_file() && !m.file_type().is_symlink(),
            );
            if ordinary {
                let message = format!(
                    "Timor {}\npid={}\nstage={stage}\nwin32={code}\n",
                    updates::VERSION,
                    std::process::id()
                );
                // Existing atomic writer uses a new temporary file and rename;
                // do not open/truncate an arbitrary linked path.
                let _ = updates::atomic(&log, message.as_bytes());
            }
        }
    }
}
unsafe fn startup_error(stage: &str, message: &str, code: Option<u32>) {
    startup_status(stage, code);
    let code = code.map_or_else(String::new, |v| format!("\nКод Windows: {v}."));
    MessageBoxW(
        null_mut(),
        wide(&format!(
            "{message}{code}\nДиагностика: %LOCALAPPDATA%\\Timor\\startup.log"
        ))
        .as_ptr(),
        wide("Timor • Запуск").as_ptr(),
        MB_OK | MB_ICONWARNING | MB_SETFOREGROUND,
    );
}
fn valid_workarea(r: RECT) -> bool {
    match (r.right.checked_sub(r.left), r.bottom.checked_sub(r.top)) {
        (Some(w), Some(h)) => w > 0 && h > 0 && w.checked_mul(h).is_some(),
        _ => false,
    }
}
unsafe fn reveal(hw: HWND) -> bool {
    ShowWindow(
        hw,
        if IsIconic(hw) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    SetForegroundWindow(hw);
    IsWindowVisible(hw) != 0
}
fn rate(hidden: bool, other: bool, fps: u32) -> u32 {
    if hidden {
        0
    } else if fps == 0 {
        1
    } else if other {
        fps.min(3)
    } else {
        fps
    }
}
unsafe fn run() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|a| a == "--preview") {
        let mut d = Desk::new(1920, 1080, Config::default());
        d.track = Track::default();
        d.phase = 0.56;
        d.paint(0.);
        d.s.png("Timor.png");
        d.shell.menu = Some(0);
        d.cached.clear();
        d.paint(0.);
        d.s.png("Menu.png");
        d.shell.menu = Some(5);
        d.cached.clear();
        d.paint(0.);
        d.s.png("Control.png");
        d.shell.menu = Some(6);
        d.cached.clear();
        d.paint(0.);
        d.s.png("Calendar.png");
        d.shell.menu = None;
        d.shell.files.open = true;
        d.shell.top = 1;
        d.shell.files.demo();
        d.cached.clear();
        d.paint(0.);
        d.s.png("Files.png");
        d.open = true;
        d.shell.top = 0;
        d.shell.offset[1] = Some((d.size().0 - 834, 88));
        d.shell.offset[0] = Some((48, 185));
        d.tab = 2;
        d.cached.clear();
        d.paint(0.);
        d.s.png("Windows.png");
        d.open = false;
        d.shell = Default::default();
        d.cached.clear();
        d.c.current = 1;
        d.wallpaper();
        d.cached.clear();
        d.paint(0.);
        d.s.png("Aurora.png");
        d.c.current = 0;
        d.wallpaper();
        d.island = true;
        d.cached.clear();
        d.paint(0.);
        d.s.png("Island.png");
        d.island = false;
        d.open = true;
        for (i, f) in [
            (0, "Settings.png"),
            (6, "Audio.png"),
            (3, "Builder.png"),
            (4, "Panel.png"),
            (2, "Colors.png"),
        ] {
            d.tab = i;
            d.cached.clear();
            d.paint(0.);
            d.s.png(f);
        }
        d.center.refresh();
        for (i, f) in [
            (8, "Updates.png"),
            (1, "Backgrounds.png"),
            (5, "Player.png"),
            (7, "System.png"),
        ] {
            d.tab = i;
            d.cached.clear();
            d.paint(0.);
            d.s.png(f);
        }
        d.open = false;
        for i in 0..12 {
            d.cached.clear();
            d.edit().scene = i;
            d.paint(0.05);
        }
        return;
    }
    if args.iter().any(|a| a == "--bench") {
        bench();
        return;
    }
    let smoke = args.iter().any(|a| a == "--smoke");
    let name = wide(if smoke {
        "Timor.Test.Rust"
    } else {
        "Timor.Desktop.Rust"
    });
    let reveal_prior = || {
        let prior = FindWindowW(name.as_ptr(), wide("Timor").as_ptr());
        if prior.is_null() {
            return false;
        }
        if !smoke && GetWindowLongW(prior, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0 {
            startup_error("legacy-running","В фоне открыта старая версия Timor. Закройте её через «Выйти из Timor» и запустите новую версию ещё раз.",None);
            return true;
        }
        if PostMessageW(prior, WM_APP + 10, 0, 0) == 0 && !smoke {
            let code = GetLastError();
            startup_error("existing-window", "Timor уже запущен, но окно не ответило. Закройте предыдущий Timor и повторите запуск.", Some(code));
        }
        true
    };
    if reveal_prior() {
        return;
    }
    if !smoke {
        startup_status("checking-active-release", None);
        if updates::redirect(&args) || reveal_prior() {
            return;
        }
        startup_status("registering-window", None);
    }
    let instance = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(proc),
        hInstance: instance,
        lpszClassName: name.as_ptr(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: tray::icon(32),
        ..zeroed()
    };
    if RegisterClassW(&wc) == 0 {
        let code = GetLastError();
        if !smoke {
            startup_error(
                "register-class-failed",
                "Не удалось зарегистрировать окно. Timor завершит работу.",
                Some(code),
            );
        }
        return;
    }
    let mut r = screen(null_mut());
    if !valid_workarea(r) {
        if !smoke {
            startup_error(
                "workarea-invalid",
                "Windows не вернула доступную рабочую область. Timor завершит работу.",
                None,
            );
        }
        return;
    }
    let hw = CreateWindowExW(
        if smoke {
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT
        } else {
            WS_EX_APPWINDOW
        },
        name.as_ptr(),
        wide("Timor").as_ptr(),
        WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hw.is_null() {
        let code = GetLastError();
        if !smoke {
            startup_error(
                "create-window-failed",
                "Не удалось создать окно. Timor завершит работу.",
                Some(code),
            );
        }
        return;
    }
    if smoke {
        SetLayeredWindowAttributes(hw, 0, 0, LWA_ALPHA);
    } else {
        startup_status("initializing-desktop", None);
    }
    let mut d = Box::new(Desk::new(
        r.right - r.left,
        r.bottom - r.top,
        if smoke { Config::default() } else { load() },
    ));
    if !smoke {
        startup_status("checking-local-updates", None);
        d.center.refresh();
        d.center.check_online();
    }
    SendMessageW(hw, WM_SETICON, ICON_SMALL as _, tray::icon(16) as _);
    SendMessageW(hw, WM_SETICON, ICON_BIG as _, tray::icon(48) as _);
    if !smoke {
        startup_status("drawing-first-frame", None);
    }
    d.paint(0.);
    SetWindowLongPtrW(hw, GWLP_USERDATA, &d.s as *const _ as _);
    let mut msg: MSG = zeroed();
    let mut last = Instant::now();
    let started = last;
    let mut ticks = 0;
    let mut check = last - Duration::from_secs(2);
    let mut delay = 64;
    if SetTimer(hw, 1, delay, None) == 0 {
        let code = GetLastError();
        if !smoke {
            startup_error(
                "timer-failed",
                "Не удалось запустить обновление интерфейса. Timor завершит работу.",
                Some(code),
            );
        }
        SetWindowLongPtrW(hw, GWLP_USERDATA, 0);
        DestroyWindow(hw);
        return;
    }
    // Reveal only when the timer is ready: update confirmation must not
    // mistake a briefly visible failed startup for success.
    if smoke {
        ShowWindow(hw, SW_SHOWNOACTIVATE);
    } else if !reveal(hw) {
        let code = GetLastError();
        startup_error(
            "show-window-failed",
            "Не удалось показать окно Timor. Программа завершит работу.",
            Some(code),
        );
        KillTimer(hw, 1);
        SetWindowLongPtrW(hw, GWLP_USERDATA, 0);
        DestroyWindow(hw);
        return;
    } else {
        InvalidateRect(hw, null(), 0);
        UpdateWindow(hw);
        startup_status("visible-ready", None);
    }
    let mut run_failed = false;
    loop {
        let received = GetMessageW(&mut msg, null_mut(), 0, 0);
        if received <= 0 {
            if received < 0 {
                let code = GetLastError();
                run_failed = true;
                if !smoke {
                    startup_error(
                        "message-loop-failed",
                        "Windows остановила обработку сообщений Timor. Программа завершит работу.",
                        Some(code),
                    );
                }
            }
            break;
        }
        if msg.hwnd != hw {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            continue;
        }
        let mut draw = false;
        let mut pt = POINT {
            x: msg.lParam as i16 as i32,
            y: (msg.lParam >> 16) as i16 as i32,
        };
        if msg.message == WM_MOUSEWHEEL {
            ScreenToClient(hw, &mut pt);
        }
        let x = (pt.x as f32 / d.s.scale).round() as i32;
        let y = (pt.y as f32 / d.s.scale).round() as i32;
        match msg.message {
            WM_TIMER => {
                if smoke {
                    ticks += 1;
                    if started.elapsed().as_secs() >= 4 {
                        let mut rc: RECT = zeroed();
                        GetWindowRect(hw, &mut rc);
                        let result=format!("native visible={} active={} bounds={}x{} ticks={} hidden={} ws_mib={:.2} covered_self={}",IsWindowVisible(hw),GetForegroundWindow()==hw,rc.right-rc.left,rc.bottom-rc.top,ticks,d.hidden,ws(),covered(hw,r));
                        fs::write(
                            "smoke.txt",
                            format!("{result} icon={}", !tray::icon(32).is_null()),
                        )
                        .unwrap();
                        break;
                    }
                }
                if d.shell.files.poll() || d.pad.poll() {
                    d.cached.clear();
                }
                if check.elapsed() >= Duration::from_millis(940) {
                    check = Instant::now();
                    let nr = screen(hw);
                    if (nr.left, nr.top, nr.right, nr.bottom) != (r.left, r.top, r.right, r.bottom)
                        && valid_workarea(nr)
                    {
                        r = nr;
                        d.cached.clear();
                        d.s = Surface::new(r.right - r.left, r.bottom - r.top);
                        d.wallpaper();
                        SetWindowPos(
                            hw,
                            null_mut(),
                            r.left,
                            r.top,
                            d.s.w,
                            d.s.h,
                            SWP_NOACTIVATE | SWP_NOZORDER,
                        );
                    }
                    let fg = GetForegroundWindow();
                    let other = fg != hw;
                    // Minimized or behind a full-screen program: stop drawing.
                    d.hidden = !smoke && (IsIconic(hw) != 0 || other && covered(fg, r));
                    if d.hidden {
                        let since = *d.hidden_at.get_or_insert_with(Instant::now);
                        if d.video.is_some() && (since.elapsed().as_secs() >= 30 || d.low) {
                            d.video = None;
                            d.paused_video = true;
                        }
                        if since.elapsed().as_secs() > 15 {
                            d.thumbs = vec![];
                            d.still = vec![];
                            d.cached.clear();
                        }
                    } else {
                        d.hidden_at = None;
                        if d.paused_video {
                            d.wallpaper();
                        }
                    }
                    d.audio
                        .sleep
                        .store(d.hidden || !d.local.is_empty(), Ordering::Relaxed);
                    d.refresh();

                    if d.online_update(hw) {
                        d.cached.clear();
                    }
                    let idle = d.profile().scene == 11
                        && d.video.is_none()
                        && !d.track.playing
                        && d.levels.iter().all(|&v| v < 0.015);
                    let budget = if idle {
                        0
                    } else if d.low {
                        d.c.fps.min(5)
                    } else if d.ac {
                        d.c.fps
                    } else {
                        d.c.fps.min(8)
                    };
                    let fps = rate(d.hidden, other, budget);
                    let new = if !d.hidden && (d.shell.files.waiting() || d.pad.waiting()) {
                        50
                    } else if fps == 0 {
                        1000
                    } else {
                        1000 / fps
                    };
                    if new != delay {
                        delay = new;
                        if SetTimer(hw, 1, delay, None) == 0 {
                            let code = GetLastError();
                            run_failed = true;
                            if !smoke {
                                startup_error(
                                    "timer-update-failed",
                                    "Обновление интерфейса остановлено. Timor завершит работу.",
                                    Some(code),
                                );
                            }
                            break;
                        }
                    }
                }
                draw = !d.hidden
                    && (d.cached.is_empty()
                        || (d.c.fps > 0 && (d.profile().scene != 11 || d.video.is_some()))
                        || d.track.playing
                        || d.levels.iter().any(|&v| v > 0.015));
                if !draw
                    && !d.hidden
                    && (d.video.is_some() || d.c.fps > 0 && d.audio.peak() > 0.015)
                {
                    draw = true;
                }
            }
            WM_MOUSEMOVE => {
                if let Some((i, dx, dy)) = d.shell.moving {
                    d.shell.offset[i] = Some((x - dx, y - dy));
                    draw = true;
                } else if let Some(i) = d.eq_drag {
                    d.move_eq(i, y);
                    draw = true;
                } else if let Some((i, dx, dy)) = d.drag {
                    let (vw, vh) = d.size();
                    let [_, _, a, b] = d.bounds(i);
                    let pos = [
                        (x - dx).clamp(6, (vw - a - 6).max(6)),
                        (y - dy).clamp(56, (vh - b - 88).max(56)),
                        1,
                    ];
                    if i == 6 {
                        d.edit().custom.pos = pos;
                    } else {
                        d.edit().cards[i] = pos;
                    }
                    draw = true;
                } else {
                    let h = d.hit(x, y);
                    if let (Some(k), Some(Act::Menu(j))) = (d.shell.menu, h) {
                        if k < 5 && j < 5 && k != j {
                            d.shell.menu = Some(j);
                            draw = true;
                        }
                    }
                    if h != d.hover {
                        d.hover = h;
                        draw = true;
                    }
                }
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if d.shell.moving.take().is_some() {
                    ReleaseCapture();
                    draw = true;
                }
                if d.eq_drag.take().is_some() || d.drag.take().is_some() {
                    ReleaseCapture();
                    d.save();
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONUP => {
                let right = msg.message == WM_RBUTTONUP;
                let double = msg.message == WM_LBUTTONDBLCLK;
                if double
                    && !matches!(
                        d.hit(x, y),
                        Some(
                            Act::MoveWindow(_)
                                | Act::File(_)
                                | Act::Key(_)
                                | Act::Month(_)
                                | Act::Navigate(_)
                        )
                    )
                {
                    continue;
                }
                if !d.pad.open && !d.clock && !d.island && d.shell.menu.is_none() {
                    if let Some(i) = d.window_at(x, y) {
                        d.shell.top = i;
                    }
                }
                match d.hit(x, y) {
                    Some(Act::MoveWindow(i)) if !right => {
                        if double {
                            d.action(hw, Act::ZoomWin(i), false);
                        } else if !d.shell.large[i] {
                            let ([l, t, ..], _) = d.window_rect(i);
                            d.shell.moving = Some((i, x - l, y - t));
                            SetCapture(hw);
                        }
                    }
                    Some(Act::File(i)) if double && d.shell.files.selected == Some(i) => {
                        d.action(hw, Act::OpenFile, false);
                    }
                    Some(Act::EqSlide(i)) if !right => {
                        d.eq_drag = Some(i);
                        d.move_eq(i, y);
                        SetCapture(hw);
                    }
                    Some(Act::Seek) if !right => {
                        d.seek_to(x, y);
                    }
                    Some(Act::Drag(i)) if !right => {
                        let [a, b, _, _] = d.bounds(i);
                        d.drag = Some((i, x - a, y - b));
                        SetCapture(hw);
                    }
                    Some(a)
                        if !right || matches!(a, Act::User(_) | Act::Wall | Act::PickApp(_)) =>
                    {
                        d.action(hw, a, right);
                    }
                    _ => {
                        d.shell.menu = None;
                        if right && !d.pad.open && d.window_at(x, y).is_none() {
                            d.action(hw, Act::Settings, false);
                        }
                        d.island = false;
                    }
                }
                draw = true;
            }
            WM_MOUSEWHEEL if d.pad.open => {
                d.pad.turn((msg.wParam >> 16) as i16 <= 0);
                draw = true;
            }
            WM_MOUSEWHEEL if d.shell.menu.is_none() && !d.clock && d.window_at(x, y) == Some(1) => {
                d.shell.files.scroll(if (msg.wParam >> 16) as i16 <= 0 {
                    3
                } else {
                    -3
                });
                draw = true;
            }
            WM_CHAR if d.pad.open => {
                if let Some(ch) = char::from_u32(msg.wParam as u32) {
                    if ch == '\u{8}' {
                        d.pad.query.pop();
                    } else if !ch.is_control() && d.pad.query.chars().count() < 44 {
                        d.pad.query.push(ch);
                    } else {
                        continue;
                    }
                    d.pad.page = 0;
                    draw = true;
                }
            }
            WM_CHAR
                if d.front() == Some(1)
                    && d.shell.files.searching
                    && d.shell.menu.is_none()
                    && !d.clock
                    && !d.island =>
            {
                if let Some(ch) = char::from_u32(msg.wParam as u32) {
                    d.shell.files.input(ch);
                    draw = true;
                }
            }
            WM_KEYDOWN if msg.wParam == 0x1b => {
                if d.shell.menu.take().is_some() {
                    d.hover = None;
                } else if d.pad.open {
                    if d.pad.query.is_empty() {
                        d.pad.open = false;
                    } else {
                        d.pad.query.clear();
                        d.pad.page = 0;
                    }
                } else if d.clock {
                    d.clock = false;
                } else if d.island {
                    d.island = false;
                } else if d.front() == Some(1) && d.shell.files.searching {
                    d.shell.files.end_search();
                } else if let Some(i) = d.front() {
                    d.close_window(i, false);
                }
                draw = true;
            }
            WM_KEYDOWN => {
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                let k = msg.wParam as u16;
                let mut action = None;
                if d.pad.open {
                    match k {
                        VK_RETURN => {
                            action = d
                                .pad
                                .matches()
                                .get(d.pad.page * icons::PER_PAGE)
                                .copied()
                                .map(Act::PickApp)
                        }
                        VK_LEFT | VK_RIGHT => d.pad.turn(k == VK_RIGHT),
                        VK_SPACE if ctrl => d.pad.open = false,
                        _ => {
                            TranslateMessage(&msg);
                            continue;
                        }
                    }
                } else if !d.clock {
                    if ctrl {
                        action = match k {
                            VK_SPACE => Some(Act::Apps),
                            VK_OEM_COMMA => Some(Act::Settings),
                            VK_N => Some(Act::Files),
                            VK_F if d.front() == Some(1) => Some(Act::Navigate(5)),
                            VK_M => d.front().map(Act::MiniWin),
                            VK_W => d.front().map(Act::CloseWin),
                            _ => None,
                        };
                    } else if d.front() == Some(1) && d.shell.menu.is_none() && !d.island {
                        match k {
                            VK_RETURN => action = Some(Act::OpenFile),
                            VK_BACK if !d.shell.files.searching => action = Some(Act::Navigate(-1)),
                            VK_F5 => action = Some(Act::Navigate(4)),
                            VK_UP | VK_DOWN => {
                                d.shell.files.select(if k == VK_UP { -1 } else { 1 })
                            }
                            _ => {
                                if d.shell.files.searching {
                                    TranslateMessage(&msg);
                                }
                                continue;
                            }
                        }
                    } else {
                        continue;
                    }
                }
                if let Some(a) = action {
                    d.action(hw, a, false);
                }
                draw = true;
            }
            m if m == WM_APP + 10 => {
                d.hidden = false;
                d.cached.clear();
                if !reveal(hw) {
                    run_failed = true;
                    break;
                }
                draw = true;
            }
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if draw {
            if delay > 50
                && (d.shell.files.waiting() || d.pad.waiting())
                && SetTimer(hw, 1, 50, None) != 0
            {
                delay = 50;
            }
            if msg.message != WM_TIMER {
                d.cached.clear();
            }
            d.paint(last.elapsed().as_secs_f32());
            last = Instant::now();
            InvalidateRect(hw, null(), 0);
            UpdateWindow(hw);
        }
    }
    KillTimer(hw, 1);
    if !smoke && !run_failed {
        if d.center.pending.is_none() {
            d.save();
        }
        startup_status("closed", None);
    }
    SetWindowLongPtrW(hw, GWLP_USERDATA, 0);
    DestroyWindow(hw);
    let next = d.center.pending.take();
    drop(d);
    if !run_failed {
        if let Some(next) = next {
            updates::finish(next);
        }
    }
}
fn main() {
    unsafe { run() }
}
unsafe fn bench() {
    let mut d = Desk::new(1920, 1080, Config::default());
    d.paint(0.);
    GdiFlush();
    let mut log = String::new();
    for (label, hidden, other, cap) in [
        ("visible", false, false, 15),
        ("default", false, false, 12),
        ("partial", false, true, 15),
        ("static", false, false, 0),
        ("covered", true, true, 15),
    ] {
        d.hidden = hidden;
        d.c.fps = cap;
        d.audio.sleep.store(hidden, Ordering::Relaxed);
        d.cached.clear();
        let fps = rate(hidden, other, cap);
        let interval = Duration::from_secs_f64(1. / fps.max(1) as f64);
        let start = Instant::now();
        let mut frames = 0;
        let mut ticks = 0;
        let mut cpu0 = cpu();
        let mut draw_time = Duration::ZERO;
        while start.elapsed().as_secs() < 5 {
            let tick = Instant::now();
            if ticks % fps.max(1) == 0 {
                d.refresh();
            }
            if !hidden && (cap > 0 || d.cached.is_empty()) {
                d.paint(interval.as_secs_f32());
                GdiFlush();
                frames += 1;
            }
            draw_time += tick.elapsed();
            ticks += 1;
            std::thread::sleep(interval.saturating_sub(tick.elapsed()));
        }
        cpu0 = cpu() - cpu0;
        log.push_str(&format!("{label} frames={frames} elapsed={:.3} cpu_one_core={:.3}% avg_tick_ms={:.3} ws_mib={:.2}\n",start.elapsed().as_secs_f64(),cpu0*100./start.elapsed().as_secs_f64(),draw_time.as_secs_f64()*1000./ticks as f64,ws()));
        let _ = fs::write("measure.txt", &log);
    }
}
unsafe fn cpu() -> f64 {
    use windows_sys::Win32::System::Threading::*;
    let mut a = zeroed();
    let mut b = zeroed();
    let mut c: FILETIME = zeroed();
    let mut d: FILETIME = zeroed();
    GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut c, &mut d);
    let val = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
    (val(c) + val(d)) as f64 / 1e7
}
unsafe fn ws() -> f64 {
    use windows_sys::Win32::System::{ProcessStatus::*, Threading::*};
    let mut m: PROCESS_MEMORY_COUNTERS = zeroed();
    K32GetProcessMemoryInfo(
        GetCurrentProcess(),
        &mut m,
        size_of::<PROCESS_MEMORY_COUNTERS>() as _,
    );
    m.WorkingSetSize as f64 / 1048576.
}
#[test]
fn budgets() {
    assert_eq!(rate(true, true, 30), 0);
    assert_eq!(rate(false, true, 30), 3);
    assert_eq!(rate(false, false, 0), 1);
}
#[test]
fn settings_roundtrip() {
    let c = Config::default();
    let b = serde_json::to_string(&c).unwrap();
    let next: Config = serde_json::from_str(&b).unwrap();
    for i in 0..5 {
        assert_eq!(next.profiles[i].scene, c.profiles[i].scene);
        assert_eq!(next.profiles[i].cards, c.profiles[i].cards);
    }
    assert_eq!(next.gains, [0; 10]);
}
mod player;
mod video;

#[test]
fn desktop_layout() {
    unsafe {
        let mut d = Desk::new(1920, 1080, Config::default());
        d.track = Track::default();
        d.paint(0.);
        let (w, h) = d.size();
        assert!(d.hit(w / 2, 18) == Some(Act::Island));
        assert!(d.hit(34, 24) == Some(Act::Menu(0)));
        assert!(d.hit(40, 100) == Some(Act::Drag(0)));
        d.open = true;
        for tab in 0..9 {
            d.tab = tab;
            d.cached.clear();
            d.paint(0.);
            assert!(d.hit((w - 812) / 2 + 50, (h - 562) / 2 + 106) == Some(Act::Tab(0)));
        }
        d.tab = 6;
        d.cached.clear();
        d.paint(0.);
        for k in 0..10 {
            let x = (w - 812) / 2 + 227 + 36 + k as i32 * 54;
            assert!(d.hit(x, (h - 562) / 2 + 245) == Some(Act::EqSlide(k)));
        }
        d.move_eq(0, (h - 562) / 2 + 184);
        assert_eq!(d.c.gains[0], 9);
        d.move_eq(9, (h - 562) / 2 + 326);
        assert_eq!(d.c.gains[9], -9);
        for i in 0..5 {
            d.c.current = i;
            d.wallpaper();
            d.open = false;
            d.cached.clear();
            d.paint(0.01);
            for j in 0..6 {
                let [x, y, a, b] = d.bounds(j);
                assert!(x >= 0 && y >= 0 && x + a <= w && y + b <= h);
            }
        }
    }
}

#[test]
fn startup_workarea_validation() {
    let area = |left, top, right, bottom| RECT {
        left,
        top,
        right,
        bottom,
    };
    assert!(valid_workarea(area(0, 0, 1920, 1080)));
    assert!(valid_workarea(area(-1920, 0, 0, 1080)));
    assert!(!valid_workarea(area(0, 0, 0, 1080)));
    assert!(!valid_workarea(area(100, 0, 20, 1080)));
    assert!(!valid_workarea(area(i32::MIN, 0, i32::MAX, 1)));
    assert!(!valid_workarea(area(0, 0, 100000, 100000)));
}

#[cfg(test)]
mod desktop_tests;
