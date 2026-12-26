use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use windows::{
    Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager,
    Win32::{
        Media::Audio::{Endpoints::IAudioMeterInformation, *},
        System::{Com::*, WinRT::*},
    },
};
#[derive(Default, Clone)]
pub struct Track {
    pub pic: Option<Arc<Vec<u32>>>,
    pub name: String,
    pub artist: String,
    pub seconds: f64,
    pub duration: f64,
    pub playing: bool,
}
pub struct Audio {
    pub info: Arc<Mutex<Track>>,
    pub sleep: Arc<AtomicBool>,
    meter: Option<IAudioMeterInformation>,
    retry: std::time::Instant,
}
unsafe fn device() -> windows::core::Result<IAudioMeterInformation> {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    e.GetDefaultAudioEndpoint(eRender, eMultimedia)?
        .Activate(CLSCTX_ALL, None)
}
fn artwork(
    p: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<Arc<Vec<u32>>> {
    let stream = p.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let reader =
        windows::Storage::Streams::DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?)
            .ok()?;
    let read = reader.LoadAsync(size as u32).ok()?.get().ok()?;
    let mut b = vec![0; read as usize];
    reader.ReadBytes(&mut b).ok()?;
    let pic = image::load_from_memory(&b)
        .ok()?
        .resize_to_fill(128, 128, image::imageops::FilterType::Triangle)
        .into_rgb8();
    Some(Arc::new(
        pic.pixels()
            .map(|p| u32::from_be_bytes([0, p[0], p[1], p[2]]))
            .collect(),
    ))
}
fn read(m: &Manager, old: &Track) -> windows::core::Result<Track> {
    let s = m.GetCurrentSession()?;
    let p = s.TryGetMediaPropertiesAsync()?.get()?;
    let mut t = Track {
        name: p.Title()?.to_string(),
        artist: p.Artist()?.to_string(),
        playing: s.GetPlaybackInfo()?.PlaybackStatus()?.0 == 4,
        ..Track::default()
    };
    t.pic = if t.name == old.name && t.artist == old.artist {
        old.pic.clone()
    } else {
        artwork(&p)
    };
    if let Ok(x) = s.GetTimelineProperties() {
        t.seconds = x.Position()?.Duration as f64 / 1e7;
        t.duration = x.EndTime()?.Duration as f64 / 1e7;
        if t.playing {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64()
                + 11644473600.;
            t.seconds += (now - x.LastUpdatedTime()?.UniversalTime as f64 / 1e7).max(0.);
        }
    }
    Ok(t)
}
impl Audio {
    pub unsafe fn new() -> Self {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let info = Arc::new(Mutex::new(Track::default()));
        let out = info.clone();
        let sleep = Arc::new(AtomicBool::new(false));
        let suspended = sleep.clone();
        std::thread::spawn(move || {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
            if let Ok(m) = Manager::RequestAsync().and_then(|op| op.get()) {
                loop {
                    if !suspended.load(Ordering::Relaxed) {
                        let old = out.lock().unwrap().clone();
                        let t = read(&m, &old).unwrap_or_default();
                        *out.lock().unwrap() = t;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
            }
        });
        Self {
            info,
            sleep,
            meter: device().ok(),
            retry: std::time::Instant::now(),
        }
    }
    pub unsafe fn peak(&mut self) -> f32 {
        if self.retry.elapsed().as_secs() >= 12 {
            self.meter = device().ok();
            self.retry = std::time::Instant::now();
        }
        self.meter
            .as_ref()
            .and_then(|x| x.GetPeakValue().ok())
            .unwrap_or_default()
            .clamp(0., 1.)
            .sqrt()
    }
}
pub fn lyrics(s: &str) -> Vec<(u32, String)> {
    let mut list = vec![];
    for l in s.lines() {
        let mut rest = l.trim_start_matches('\u{feff}');
        let mut tags = vec![];
        while let Some((tag, text)) = rest.strip_prefix('[').and_then(|x| x.split_once(']')) {
            rest = text;
            if let Some((a, b)) = tag.split_once(':') {
                if let (Ok(m), Ok(sec)) = (a.parse::<u16>(), b.parse::<f32>()) {
                    if (0.0..60.).contains(&sec) {
                        tags.push(m as u32 * 60000 + (sec * 1000.).round() as u32);
                    }
                }
            }
        }
        for ms in tags {
            list.push((ms, rest.trim().to_owned()));
        }
    }
    list.sort_by_key(|x| x.0);
    list
}
#[test]
fn lrc() {
    assert_eq!(
        lyrics("[00:14.25][00:01.50]X\n[ar:name]")
            .iter()
            .map(|x| x.0)
            .collect::<Vec<_>>(),
        [1500, 14250]
    );
}
