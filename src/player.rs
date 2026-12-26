use windows::{
    core::{Error, Result, HRESULT, HSTRING},
    Foundation::TimeSpan,
    Media::{Audio::*, Render::AudioRenderCategory},
    Storage::StorageFile,
};
// HRESULT of ERROR_NOT_FOUND: no usable audio output.
const NO_DEVICE: HRESULT = HRESULT(0x80070490_u32 as i32);
pub struct Player {
    graph: AudioGraph,
    node: AudioFileInputNode,
    eq: Vec<EqualizerEffectDefinition>,
    _output: AudioDeviceOutputNode,
}
impl Player {
    pub fn open(file: &str, gains: [i8; 10]) -> Result<Self> {
        let settings = AudioGraphSettings::Create(AudioRenderCategory::Media)?;
        // On failure Windows returns S_OK and a null object, so check the status.
        let created = AudioGraph::CreateAsync(&settings)?.get()?;
        let status = created.Status()?;
        if status != AudioGraphCreationStatus::Success {
            return Err(Error::new(NO_DEVICE, format!("AudioGraph: {status:?}")));
        }
        let graph = created.Graph()?;
        let created = graph.CreateDeviceOutputNodeAsync()?.get()?;
        let status = created.Status()?;
        if status != AudioDeviceNodeCreationStatus::Success {
            return Err(Error::new(NO_DEVICE, format!("Audio output: {status:?}")));
        }
        let output = created.DeviceOutputNode()?;
        let source = StorageFile::GetFileFromPathAsync(&HSTRING::from(file))?.get()?;
        let created = graph.CreateFileInputNodeAsync(&source)?.get()?;
        let status = created.Status()?;
        if status != AudioFileNodeCreationStatus::Success {
            let code = created.ExtendedError()?;
            return Err(Error::new(code, format!("Audio file: {status:?}")));
        }
        let node = created.FileInputNode()?;
        node.AddOutgoingConnection(&output)?;
        let mut eq = Vec::new();
        for group in 0..3 {
            let part = EqualizerEffectDefinition::Create(&graph)?;
            let bands = part.Bands()?;
            for j in 0..4 {
                let b = bands.GetAt(j as u32)?;
                let k = group * 4 + j;
                if k < 10 {
                    b.SetFrequencyCenter(
                        [
                            31., 63., 125., 250., 500., 1000., 2000., 4000., 8000., 16000.,
                        ][k],
                    )?;
                    b.SetBandwidth(1.)?;
                }
                b.SetGain(1.)?;
            }
            node.EffectDefinitions()?.Append(&part)?;
            eq.push(part);
        }
        let p = Self {
            graph,
            node,
            eq,
            _output: output,
        };
        p.adjust(gains)?;
        Ok(p)
    }
    pub fn adjust(&self, gains: [i8; 10]) -> Result<()> {
        for (i, g) in gains.into_iter().enumerate() {
            self.eq[i / 4]
                .Bands()?
                .GetAt((i % 4) as u32)?
                .SetGain(10f64.powf(g.clamp(-9, 9) as f64 / 20.))?;
        }
        let max = (*gains.iter().max().unwrap()).max(0);
        self.node.SetOutgoingGain(10f64.powf(-(max as f64) / 20.))
    }
    pub fn duration(&self) -> f64 {
        self.node
            .Duration()
            .map(|t| t.Duration as f64 / 1e7)
            .unwrap_or_default()
    }
    pub fn seek(&self, f: f64) {
        let _ = self.node.Seek(TimeSpan {
            Duration: (f * self.duration() * 1e7) as i64,
        });
    }
    pub fn seconds(&self) -> f64 {
        self.node
            .Position()
            .map(|t| t.Duration as f64 / 1e7)
            .unwrap_or_default()
    }
    pub fn play(&self, go: bool) -> Result<()> {
        if go {
            if self.seconds() >= self.duration() - 0.05 {
                self.node.Seek(TimeSpan { Duration: 0 })?;
            }
            self.graph.Start()
        } else {
            self.graph.Stop()
        }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.graph.Stop();
        let _ = self.graph.Close();
    }
}
#[test]
fn silent_file() {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        );
    }
    let mut v = vec![];
    v.extend(b"RIFF");
    v.extend((44100u32 * 2 + 36).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend([1, 0, 1, 0]);
    v.extend(44100u32.to_le_bytes());
    v.extend(88200u32.to_le_bytes());
    v.extend([2, 0, 16, 0]);
    v.extend(b"data");
    v.extend(88200u32.to_le_bytes());
    v.resize(88244, 0);
    let file = std::env::temp_dir().join(format!("timor-silence-{}.wav", std::process::id()));
    std::fs::write(&file, v).unwrap();
    let p = match Player::open(&file.to_string_lossy(), [0; 10]) {
        Ok(p) => p,
        // Hosted CI runners have no sound card. Elsewhere this is a failure.
        Err(e) if e.code() == NO_DEVICE && std::env::var_os("CI").is_some() => {
            eprintln!("silent_file skipped: {}", e.message());
            let _ = std::fs::remove_file(file);
            return;
        }
        Err(e) => panic!("Player::open: {e:?}"),
    };
    assert!((p.duration() - 1.).abs() < 0.05);
    p.adjust([3, 0, -3, 1, 0, 2, 0, -1, 2, -1]).unwrap();
    p.play(true).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(220));
    p.play(false).unwrap();
    assert!(p.seconds() > 0.0);
    drop(p);
    let _ = std::fs::remove_file(file);
}
