//! Track playback events, open an output monitor only while rendering is needed.
//! No default recording-device fallback. Raw samples stay in a bounded stack buffer.
use super::analysis::{Analyzer, Levels, BANDS, N, RATE};
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::{
    mpsc::{self, Receiver, RecvTimeoutError, Sender},
    Arc, Mutex,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Playing,
    Unavailable,
    Paused,
}
#[derive(Clone, Copy)]
pub struct Frame {
    pub levels: Levels,
    pub state: State,
}
impl Frame {
    pub fn empty(state: State) -> Self {
        Self {
            levels: [0.; BANDS],
            state,
        }
    }
}
type Latest = Arc<Mutex<Frame>>;
enum Event {
    Refresh,
    Enable(bool),
    Exit,
}

pub struct Engine {
    tx: Sender<Event>,
    worker: Option<JoinHandle<()>>,
    latest: Latest,
    enabled: bool,
}
impl Engine {
    pub fn new(quiet: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let latest = Arc::new(Mutex::new(Frame::empty(State::Idle)));
        let copy = latest.clone();
        let notify = tx.clone();
        let worker = thread::spawn(move || supervise(copy, rx, notify, quiet));
        Self {
            tx,
            worker: Some(worker),
            latest,
            enabled: true,
        }
    }
    pub fn enable(&mut self, active: bool) {
        if active != self.enabled {
            self.enabled = active;
            let _ = self.tx.send(Event::Enable(active));
        }
    }
    pub fn current(&self) -> Frame {
        *self.latest.lock().unwrap()
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.tx.send(Event::Exit);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}
struct Pipe {
    child: Child,
    reader: Option<JoinHandle<()>>,
}
impl Pipe {
    fn open(
        mut cmd: Command,
        reader: impl FnOnce(std::process::ChildStdout) + Send + 'static,
    ) -> Option<Self> {
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let stdout = child.stdout.take()?;
        Some(Self {
            child,
            reader: Some(thread::spawn(move || reader(stdout))),
        })
    }
    fn ended(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(h) = self.reader.take() {
            let _ = h.join();
        }
    }
}
fn subscribe(tx: Sender<Event>) -> Option<Pipe> {
    let mut cmd = Command::new("stdbuf");
    cmd.env("LC_ALL", "C").args(["-oL", "pactl", "subscribe"]);
    Pipe::open(cmd, move |out| {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if (line.contains(" on sink-input ")
                || line.contains(" on server ")
                || line.contains(" on sink #"))
                && tx.send(Event::Refresh).is_err()
            {
                break;
            }
        }
        let _ = tx.send(Event::Refresh);
    })
}
fn list(kind: &str) -> Result<String, ()> {
    let out = Command::new("timeout")
        .env("LC_ALL", "C")
        .args(["-k", "1", "2", "pactl", "list", kind])
        .output()
        .map_err(|_| ())?;
    if !out.status.success() {
        return Err(());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
fn active_sink(inputs: &str) -> Option<u32> {
    inputs.split("Sink Input #").skip(1).find_map(|block| {
        let mut id = None;
        let mut playing = false;
        for key in block.lines().map(str::trim) {
            if let Some(v) = key.strip_prefix("Sink: ") {
                id = v.parse().ok()
            }
            if key == "Corked: no" {
                playing = true
            }
            if key == "Mute: yes" {
                return None;
            }
        }
        if playing {
            id
        } else {
            None
        }
    })
}
fn monitor(sinks: &str, id: u32) -> Option<String> {
    sinks.split("Sink #").skip(1).find_map(|block| {
        let mut lines = block.lines();
        if lines.next()?.trim().parse::<u32>().ok()? != id {
            return None;
        }
        let source = lines.find_map(|s| s.trim().strip_prefix("Monitor Source: "))?;
        if source.ends_with(".monitor") && source.len() > 8 && !source.contains(char::is_whitespace)
        {
            Some(source.to_owned())
        } else {
            None
        }
    })
}
fn playback() -> Result<Option<String>, ()> {
    let Some(sink) = active_sink(&list("sink-inputs")?) else {
        return Ok(None);
    };
    monitor(&list("sinks")?, sink).map(Some).ok_or(())
}
fn capture(source: &str, latest: Latest, quiet: bool, tx: Sender<Event>) -> Option<Pipe> {
    let mut cmd = Command::new("parec");
    cmd.args([
        "--raw",
        "--channels=1",
        "--format=s16le",
        "--latency-msec=48",
        "--client-name=Timor Spectrum",
    ])
    .arg(format!("--rate={RATE}"))
    .arg(format!("--device={source}"));
    Pipe::open(cmd, move |mut out| {
        let mut analyzer = Analyzer::new();
        let mut buffer = [0; N * 2];
        let mut skip = false;
        while out.read_exact(&mut buffer).is_ok() {
            if quiet {
                skip = !skip;
                if skip {
                    continue;
                }
            }
            let levels = analyzer.frame(&buffer);
            *latest.lock().unwrap() = Frame {
                levels,
                state: State::Playing,
            };
        }
        let _ = tx.send(Event::Refresh);
    })
}
fn supervise(latest: Latest, rx: Receiver<Event>, tx: Sender<Event>, quiet: bool) {
    let mut watch = None::<Pipe>;
    let mut pipe = None::<Pipe>;
    let mut source = None::<String>;
    let mut active = true;
    let mut refresh = true;
    let mut failed = false;
    loop {
        if active && refresh {
            failed = false;
            if watch.as_mut().is_some_and(Pipe::ended) {
                watch = None;
            }
            if watch.is_none() {
                watch = subscribe(tx.clone())
            }
            if pipe.as_mut().is_some_and(Pipe::ended) {
                pipe = None;
                source = None;
                failed = true;
            }
            let target = if failed { Err(()) } else { playback() };
            let device = target.as_ref().ok().and_then(|v| v.as_ref());
            if device != source.as_ref() {
                drop(pipe.take());
                source = None;
                if let Some(name) = device {
                    pipe = capture(name, latest.clone(), quiet, tx.clone());
                    if pipe.is_some() {
                        source = Some(name.clone())
                    }
                }
            }
            failed = target.is_err() || (device.is_some() && pipe.is_none()) || watch.is_none();
            if pipe.is_none() {
                *latest.lock().unwrap() = Frame::empty(if failed {
                    State::Unavailable
                } else {
                    State::Idle
                });
            }
        }
        if !active {
            failed = false;
            drop(pipe.take());
            drop(watch.take());
            source = None;
            *latest.lock().unwrap() = Frame::empty(State::Paused);
        }
        // Events cover normal changes. Periodic reconciliation recovers from missed events.
        let delay = if failed {
            3
        } else if !active {
            3600
        } else {
            15
        };
        refresh = true;
        match rx.recv_timeout(Duration::from_secs(delay)) {
            Ok(Event::Exit) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Event::Enable(on)) => active = on,
            Ok(Event::Refresh) => {
                thread::sleep(Duration::from_millis(95));
                for e in rx.try_iter() {
                    match e {
                        Event::Exit => return,
                        Event::Enable(on) => active = on,
                        Event::Refresh => {}
                    }
                }
                if failed {
                    refresh = false;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_recording_source() {
        assert_eq!(monitor("Sink #2\n Monitor Source: mic\n", 2), None);
        assert_eq!(monitor("Sink #2\n Monitor Source: test.monitor\n", 3), None);
        assert_eq!(
            monitor("Sink #2\n Monitor Source: test.monitor\n", 2).as_deref(),
            Some("test.monitor")
        );
    }
    #[test]
    fn only_active_playback() {
        assert_eq!(active_sink("Sink Input #5\n Sink: 1\n Corked: yes\n"), None);
        assert_eq!(
            active_sink("Sink Input #1\n Sink: 1\n Corked: no\n Mute: yes\n"),
            None
        );
        assert_eq!(
            active_sink(
                "Sink Input #1\n Sink: 10\n Corked: yes\nSink Input #3\n Sink: 4\n Corked: no\n"
            ),
            Some(4)
        );
    }
}
