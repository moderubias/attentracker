//! Microphone access exists only for an explicitly enabled session. The audio
//! callback hands bounded 20 ms frames to VAD. Only a boolean leaves this module.
use anyhow::{Context, Result, bail};
use cpal::{
    Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    sync::{
        Arc, Mutex,
        mpsc::{SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use webrtc_vad::{SampleRate, Vad, VadMode};

type Block = [i16; 320];
type Signal = Arc<Mutex<Option<(Instant, bool)>>>;

pub(crate) struct Speech {
    stream: Option<Stream>,
    worker: Option<JoinHandle<()>>,
    current: Signal,
}
impl Speech {
    pub fn start() -> Result<Self> {
        let device = cpal::default_host()
            .default_input_device()
            .context("No microphone available")?;
        let source = device.default_input_config()?;
        let config = source.config();
        let current = Signal::default();
        let (tx, rx) = sync_channel::<Block>(3);
        let stream = match source.sample_format() {
            SampleFormat::I16 => build::<i16>(&device, &config, tx)?,
            SampleFormat::U16 => build::<u16>(&device, &config, tx)?,
            SampleFormat::F32 => build::<f32>(&device, &config, tx)?,
            SampleFormat::I32 => build::<i32>(&device, &config, tx)?,
            _ => bail!("Unsupported microphone sample format"),
        };
        let latest = current.clone();
        let worker = thread::Builder::new()
            .name("attent-vad".into())
            .spawn(move || {
                let mut vad =
                    Vad::new_with_rate_and_mode(SampleRate::Rate16kHz, VadMode::Aggressive);
                let mut window = 0u32;
                while let Ok(block) = rx.recv() {
                    let Ok(speech) = vad.is_voice_segment(&block) else {
                        continue;
                    };
                    window = ((window << 1) | u32::from(speech)) & 0x01ff_ffff;
                    *latest.lock().unwrap_or_else(|e| e.into_inner()) =
                        Some((Instant::now(), window.count_ones() >= 9));
                }
            })?;
        let instance = Self {
            stream: Some(stream),
            current,
            worker: Some(worker),
        };
        instance.stream.as_ref().unwrap().play()?;
        Ok(instance)
    }
    pub fn signal(&self) -> Option<bool> {
        self.current
            .lock()
            .ok()?
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(1))
            .map(|(_, value)| value)
    }
}
impl Drop for Speech {
    fn drop(&mut self) {
        drop(self.stream.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn build<T: SizedSample>(
    device: &Device,
    config: &StreamConfig,
    tx: SyncSender<Block>,
) -> Result<Stream>
where
    i16: FromSample<T>,
{
    let channels = config.channels as usize;
    let rate = config.sample_rate.0;
    anyhow::ensure!(
        channels > 0 && (8000..=384000).contains(&rate),
        "Invalid microphone format"
    );
    let mut buffer = [0; 320];
    let (mut phase, mut count, mut total, mut offset) = (0u32, 0i64, 0i64, 0usize);
    Ok(device.build_input_stream(
        config,
        move |data: &[T], _| {
            for frame in data.chunks_exact(channels) {
                let mono = frame
                    .iter()
                    .map(|&v| i16::from_sample(v) as i64)
                    .sum::<i64>()
                    / channels as i64;
                count += 1;
                total += mono;
                phase += 16000;
                if phase < rate {
                    continue;
                }
                let sample = (total / count) as i16;
                total = 0;
                count = 0;
                while phase >= rate {
                    phase -= rate;
                    buffer[offset] = sample;
                    offset += 1;
                    if offset == buffer.len() {
                        let _ = tx.try_send(buffer);
                        offset = 0;
                    }
                }
            }
        },
        |_| tracing::warn!("Microphone stream interrupted"),
        None,
    )?)
}

#[test]
fn silence_does_not_trigger_speech() {
    let mut vad = Vad::new_with_rate_and_mode(SampleRate::Rate16kHz, VadMode::Aggressive);
    for _ in 0..100 {
        assert_eq!(vad.is_voice_segment(&[0; 320]), Ok(false));
    }
}
