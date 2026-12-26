use super::*;
type Handle = *mut std::ffi::c_void;
#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> Handle;
    fn WinHttpConnect(session: Handle, host: *const u16, port: u16, reserved: u32) -> Handle;
    fn WinHttpOpenRequest(
        conn: Handle,
        verb: *const u16,
        url: *const u16,
        version: *const u16,
        referer: *const u16,
        types: *const *const u16,
        flags: u32,
    ) -> Handle;
    fn WinHttpSendRequest(
        req: Handle,
        headers: *const u16,
        len: u32,
        body: Handle,
        size: u32,
        total: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(req: Handle, reserved: Handle) -> i32;
    fn WinHttpReadData(req: Handle, buf: *mut u8, len: u32, received: *mut u32) -> i32;
    fn WinHttpCloseHandle(h: Handle) -> i32;
    fn WinHttpSetTimeouts(h: Handle, a: i32, b: i32, c: i32, d: i32) -> i32;
}
struct Http(Handle);
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn handle(h: Handle) -> Option<Http> {
    (!h.is_null()).then(|| Http(h))
}
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
unsafe fn request(url: &str) -> Option<Vec<u8>> {
    let session = handle(WinHttpOpen(
        wide("Timor Desktop/0.3").as_ptr(),
        4,
        null(),
        null(),
        0,
    ))?;
    WinHttpSetTimeouts(session.0, 3500, 3500, 3500, 5000);
    let conn = handle(WinHttpConnect(
        session.0,
        wide("lrclib.net").as_ptr(),
        443,
        0,
    ))?;
    let r = handle(WinHttpOpenRequest(
        conn.0,
        wide("GET").as_ptr(),
        wide(url).as_ptr(),
        null(),
        null(),
        null(),
        0x800000,
    ))?;
    if WinHttpSendRequest(r.0, null(), 0, null_mut(), 0, 0, 0) == 0
        || WinHttpReceiveResponse(r.0, null_mut()) == 0
    {
        return None;
    }
    let mut out = Vec::new();
    let mut b = [0; 8192];
    let mut len = 0;
    while out.len() < 1_048_576 {
        if WinHttpReadData(r.0, b.as_mut_ptr(), 8192, &mut len) == 0 {
            return None;
        }
        if len == 0 {
            return Some(out);
        }
        out.extend_from_slice(&b[..len as usize]);
    }
    None
}
fn lookup(artist: &str, title: &str, d: f64) -> Option<String> {
    let q = format!(
        "/api/search?artist_name={}&track_name={}",
        encode(artist),
        encode(title)
    );
    let body = unsafe { request(&q) }?;
    let list: Vec<serde_json::Value> = serde_json::from_slice(&body).ok()?;
    list.iter().find_map(|x| {
        let diff = (x["duration"].as_f64().unwrap_or_default() - d).abs();
        if d > 0. && diff > 5. {
            return None;
        }
        x["syncedLyrics"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    })
}
#[derive(Default)]
pub struct Finder {
    key: String,
    pending: Option<std::sync::mpsc::Receiver<Option<String>>>,
    last: Option<Instant>,
}
impl Finder {
    pub fn reset(&mut self) {
        self.pending = None;
        self.key.clear();
    }
    pub fn poll(&mut self, t: &Track, local: &str, enabled: bool, lines: &mut Vec<(u32, String)>) {
        if !enabled || !lines.is_empty() || t.name.is_empty() {
            self.pending = None;
            return;
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(s) => {
                    if let Some(s) = s {
                        *lines = lyrics(&s)
                    }
                    self.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.pending = None,
                _ => {}
            }
            return;
        }
        let (artist, title) = if local.is_empty() {
            (t.artist.as_str(), t.name.as_str())
        } else if let Some(pair) = t.name.split_once(" - ") {
            pair
        } else {
            return;
        };
        let key = format!("{artist}\0{title}");
        if key == self.key
            || artist.is_empty()
            || self.last.is_some_and(|x| x.elapsed().as_secs() < 3)
        {
            return;
        }
        self.key = key;
        self.last = Some(Instant::now());
        let (artist, title, d) = (artist.to_owned(), title.to_owned(), t.duration);
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(lookup(&artist, &title, d));
        });
    }
}
#[test]
fn query() {
    assert_eq!(encode("A & Я"), "A%20%26%20%D0%AF");
}
