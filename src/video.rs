use super::*;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use windows::{
    core::{Error, Interface, Result as WinResult, PCWSTR},
    Win32::{Media::MediaFoundation::*, System::Com::*},
};
const STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
struct Decoder {
    reader: IMFSourceReader,
    w: usize,
    h: usize,
    up: bool,
}
impl Decoder {
    unsafe fn open(path: &str) -> WinResult<Self> {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 3)?;
        let a = attributes.unwrap();
        a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
        let reader = MFCreateSourceReaderFromURL(PCWSTR(wide(path).as_ptr()), &a)?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as _, false)?;
        reader.SetStreamSelection(STREAM, true)?;
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        reader.SetCurrentMediaType(STREAM, None, &t)?;
        let out = reader.GetCurrentMediaType(STREAM)?;
        let dim = out.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (w, h) = ((dim >> 32) as usize, dim as u32 as usize);
        if w == 0 || h == 0 || w > 8192 || h > 8192 {
            return Err(Error::from_hresult(windows::core::HRESULT(
                0x80070057u32 as i32,
            )));
        }
        let up = (out.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(0) as i32) < 0;
        Ok(Self { reader, w, h, up })
    }
    unsafe fn read(&self, goal: i64) -> WinResult<Option<Frame>> {
        let mut flags = 0;
        let mut stamp = 0;
        for _ in 0..32 {
            let mut sample = None;
            self.reader.ReadSample(
                STREAM,
                0,
                None,
                Some(&mut flags),
                Some(&mut stamp),
                Some(&mut sample),
            )?;
            if flags & 2 != 0 {
                return Ok(None);
            }
            if let Some(s) = sample {
                if stamp < goal {
                    continue;
                }
                let buffer = s.ConvertToContiguousBuffer()?;
                let mut data = vec![0u8; self.w * self.h * 4];
                if let Ok(two) = buffer.cast::<IMF2DBuffer>() {
                    two.ContiguousCopyTo(&mut data)?;
                } else {
                    let mut p = null_mut();
                    let mut size = 0;
                    buffer.Lock(&mut p, None, Some(&mut size))?;
                    if size as usize >= data.len() && !p.is_null() {
                        let stride = size as usize / self.h;
                        for row in 0..self.h {
                            let from = if self.up { self.h - row - 1 } else { row };
                            std::ptr::copy_nonoverlapping(
                                p.add(from * stride),
                                data.as_mut_ptr().add(row * self.w * 4),
                                self.w * 4,
                            );
                        }
                    }
                    buffer.Unlock()?;
                }
                return Ok(Some(Frame {
                    data,
                    w: self.w as i32,
                    h: self.h as i32,
                    stamp,
                }));
            }
        }
        Ok(None)
    }
}
struct Frame {
    data: Vec<u8>,
    w: i32,
    h: i32,
    stamp: i64,
}
pub struct Video {
    tx: SyncSender<f32>,
    rx: Receiver<Frame>,
    last: Option<Frame>,
    waiting: bool,
}
impl Video {
    pub fn new(file: String) -> Self {
        let (tx, req) = sync_channel::<f32>(1);
        let (out, rx) = sync_channel(1);
        std::thread::spawn(move || unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                return;
            }
            if MFStartup(MF_VERSION, MFSTARTUP_LITE).is_ok() {
                let _ = (|| -> WinResult<()> {
                    let mut d = Decoder::open(&file)?;
                    let mut goal = 0i64;
                    let mut first = true;
                    while let Ok(delta) = req.recv() {
                        if !first {
                            goal += (delta.clamp(0., 0.25) * 1e7) as i64;
                        }
                        let f = if let Some(f) = d.read(goal)? {
                            f
                        } else {
                            d = Decoder::open(&file)?;
                            let Some(f) = d.read(0)? else { break };
                            goal = f.stamp;
                            f
                        };
                        if first {
                            goal = f.stamp;
                            first = false
                        }
                        if out.send(f).is_err() {
                            break;
                        }
                    }
                    Ok(())
                })();
                let _ = MFShutdown();
            }
            CoUninitialize();
        });
        let _ = tx.send(0.);
        Self {
            tx,
            rx,
            last: None,
            waiting: true,
        }
    }
    pub unsafe fn paint(&mut self, s: &mut Surface, dt: f32) -> bool {
        match self.rx.try_recv() {
            Ok(f) => {
                self.last = Some(f);
                self.waiting = false
            }
            Err(TryRecvError::Disconnected) => return false,
            _ => {}
        }
        if !self.waiting && dt > 0. {
            self.waiting = self.tx.try_send(dt).is_ok();
        }
        if let Some(f) = &self.last {
            let mut info: BITMAPINFO = zeroed();
            let hd = &mut info.bmiHeader;
            hd.biSize = size_of::<BITMAPINFOHEADER>() as _;
            hd.biWidth = f.w;
            hd.biHeight = -f.h;
            hd.biPlanes = 1;
            hd.biBitCount = 32;
            let z = (f.w as f32 / s.w as f32).min(f.h as f32 / s.h as f32);
            let a = (s.w as f32 * z) as i32;
            let b = (s.h as f32 * z) as i32;
            SetStretchBltMode(s.dc, COLORONCOLOR as i32);
            StretchDIBits(
                s.dc,
                0,
                0,
                s.w,
                s.h,
                (f.w - a) / 2,
                (f.h - b) / 2,
                a,
                b,
                f.data.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            GdiFlush();
        } else {
            s.data().fill(0x040509)
        }
        true
    }
}
#[test]
fn decode_sample() {
    let Ok(f) = std::env::var("TIMOR_SAMPLE") else {
        return;
    };
    let mut v = Video::new(f);
    let a =
        v.rx.recv_timeout(Duration::from_secs(8))
            .expect("video decode");
    assert!(a.data.iter().any(|&v| v > 0));
    v.tx.send(0.12).unwrap();
    let b = v.rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(b.stamp > a.stamp);
    let mut s = unsafe { Surface::new(480, 270) };
    v.last = Some(b);
    assert!(unsafe { v.paint(&mut s, 0.) });
    assert!(s.data().iter().any(|&v| v > 0));
}
