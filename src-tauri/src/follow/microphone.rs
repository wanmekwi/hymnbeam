// Microphones, through cpal: whatever rate and channels one has, what comes
// out is mono at 16 kHz.
//
// The stream lives on a thread of its own, which also mixes and resamples, so
// that the system's audio thread only ever copies. The stream is closed by the
// time what `open` returned has been dropped.

use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream, SupportedStreamConfig};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

use super::{Heard, Microphone, Microphones};

pub const RATE: usize = 16_000;
// What is passed on at a time, about: a tenth of a second.
const PIECE: usize = RATE / 10;
// No sound at all for this long, not even silence: it is gone, even if the
// system never said so. The first may be slow to come, as the system may be
// asking the operator whether HymnBeam may listen.
const FIRST: Duration = Duration::from_secs(60);
const NEXT: Duration = Duration::from_secs(5);

const NONE: &str = "No microphone was found";
const GONE: &str = "The microphone was disconnected";
const NOTHING: &str = "Nothing came from the microphone. Check that HymnBeam may use it, in the system's privacy settings";
const SILENT: &str = "The microphone stopped sending sound";
const REFUSED: &str = "HymnBeam may not use the microphone. Allow it in the system's privacy settings";
const BUSY: &str = "Another program is using the microphone";

fn explain(e: &cpal::Error) -> String {
    match e.kind() {
        ErrorKind::DeviceNotAvailable => GONE.into(),
        ErrorKind::PermissionDenied => REFUSED.into(),
        ErrorKind::DeviceBusy => BUSY.into(),
        _ => format!("The microphone failed: {e}"),
    }
}

// ---- Mono, 16 kHz -----------------------------------------------------------

pub struct Converter {
    channels: usize,
    mono: Vec<f32>,
    // None: it is 16 kHz already.
    resampler: Option<Fft<f32>>,
}

impl Converter {
    pub fn new(rate: usize, channels: usize) -> Result<Self, String> {
        if channels == 0 {
            return Err("The microphone has no channels".into());
        }
        let resampler = (rate != RATE)
            .then(|| Fft::new(rate, RATE, rate / 10, 1, FixedSync::Both))
            .transpose()
            .map_err(|e| e.to_string())?;
        Ok(Converter { channels, mono: vec![], resampler })
    }

    // Interleaved samples in, whatever is ready out.
    pub fn push(&mut self, sound: &[f32]) -> Result<Vec<f32>, String> {
        let mix = |frame: &[f32]| frame.iter().sum::<f32>() / self.channels as f32;
        self.mono.extend(sound.chunks_exact(self.channels).map(mix));
        let Some(resampler) = &mut self.resampler else {
            return Ok(if self.mono.len() < PIECE { vec![] } else { std::mem::take(&mut self.mono) });
        };
        let (mut out, mut from) = (vec![], 0);
        loop {
            let need = resampler.input_frames_next();
            let Some(piece) = self.mono.get(from..from + need) else { break };
            let piece = InterleavedSlice::new(piece, 1, need).map_err(|e| e.to_string())?;
            out.extend(resampler.process(&piece, None).map_err(|e| e.to_string())?.take_data());
            from += need;
        }
        self.mono.drain(..from);
        Ok(out)
    }
}

// ---- cpal -------------------------------------------------------------------

enum Raw {
    Sound(Vec<f32>),
    Gone(String),
    Close,
}

pub struct SystemMicrophones;

struct Open {
    say: Sender<Raw>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = self.say.send(Raw::Close);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Microphones for SystemMicrophones {
    fn list(&self) -> Vec<Microphone> {
        let Ok(devices) = cpal::default_host().input_devices() else { return vec![] };
        devices
            .filter_map(|d| {
                let name = d.description().ok()?.name().to_string();
                Some(Microphone { id: d.id().ok()?.to_string(), name })
            })
            .collect()
    }

    fn open(&self, id: Option<&str>, hear: Box<dyn Fn(Heard) + Send>) -> Result<Box<dyn Send>, String> {
        let id = id.map(str::to_string);
        let (say, raw) = channel();
        let (ready, opened) = channel();
        let its_say = say.clone();
        let thread = std::thread::spawn(move || {
            let (stream, mut converter) = match start(id.as_deref(), &its_say) {
                Ok(started) => started,
                Err(e) => {
                    let _ = ready.send(Err(e));
                    return;
                }
            };
            let _ = ready.send(Ok(()));
            let mut wait = FIRST;
            let lost = loop {
                match raw.recv_timeout(wait) {
                    Ok(Raw::Sound(sound)) => {
                        wait = NEXT;
                        match converter.push(&sound) {
                            Ok(sound) if sound.is_empty() => {}
                            Ok(sound) => hear(Heard::Audio(sound)),
                            Err(e) => break Some(format!("The microphone failed: {e}")),
                        }
                    }
                    Ok(Raw::Gone(why)) => break Some(why),
                    Err(RecvTimeoutError::Timeout) => break Some(if wait == FIRST { NOTHING } else { SILENT }.into()),
                    Ok(Raw::Close) | Err(RecvTimeoutError::Disconnected) => break None,
                }
            };
            drop(stream);
            if let Some(why) = lost {
                hear(Heard::Lost(why));
            }
        });
        opened.recv().map_err(|_| "The microphone could not be opened".to_string())??;
        Ok(Box::new(Open { say, thread: Some(thread) }))
    }
}

fn start(id: Option<&str>, say: &Sender<Raw>) -> Result<(Stream, Converter), String> {
    let host = cpal::default_host();
    let device = match id {
        Some(id) => host.device_by_id(&id.parse().map_err(|_| GONE.to_string())?).ok_or(GONE)?,
        None => host.default_input_device().ok_or(NONE)?,
    };
    let config = device.default_input_config().map_err(|e| explain(&e))?;
    let converter = Converter::new(config.sample_rate() as usize, config.channels() as usize)?;
    let stream = match config.sample_format() {
        SampleFormat::I8 => build::<i8>(&device, config, say),
        SampleFormat::I16 => build::<i16>(&device, config, say),
        SampleFormat::I24 => build::<cpal::I24>(&device, config, say),
        SampleFormat::I32 => build::<i32>(&device, config, say),
        SampleFormat::U8 => build::<u8>(&device, config, say),
        SampleFormat::U16 => build::<u16>(&device, config, say),
        SampleFormat::U24 => build::<cpal::U24>(&device, config, say),
        SampleFormat::U32 => build::<u32>(&device, config, say),
        SampleFormat::F32 => build::<f32>(&device, config, say),
        SampleFormat::F64 => build::<f64>(&device, config, say),
        other => return Err(format!("The microphone's kind of sound is not supported ({other})")),
    }?;
    stream.play().map_err(|e| explain(&e))?;
    Ok((stream, converter))
}

fn build<T: SizedSample>(device: &Device, config: SupportedStreamConfig, say: &Sender<Raw>) -> Result<Stream, String>
where
    f32: FromSample<T>,
{
    let (sound, gone) = (say.clone(), say.clone());
    device
        .build_input_stream(
            config.into(),
            move |data: &[T], _: &_| {
                let _ = sound.send(Raw::Sound(data.iter().map(|&x| f32::from_sample(x)).collect()));
            },
            move |e| match e.kind() {
                // It goes on by itself.
                ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied => {}
                _ => {
                    let _ = gone.send(Raw::Gone(explain(&e)));
                }
            },
            None,
        )
        .map_err(|e| explain(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(f: f32, rate: usize, seconds: f32) -> Vec<f32> {
        (0..(rate as f32 * seconds) as usize)
            .map(|i| (std::f32::consts::TAU * f * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    // Through a microphone with two channels, a few samples at a time.
    fn through(rate: usize, left: &[f32], right: &[f32]) -> Vec<f32> {
        let both: Vec<f32> = left.iter().zip(right).flat_map(|(&l, &r)| [l, r]).collect();
        let mut converter = Converter::new(rate, 2).unwrap();
        both.chunks(2 * 441).flat_map(|x| converter.push(x).unwrap()).collect()
    }

    fn loudness(x: &[f32]) -> f32 {
        let x = &x[x.len() / 4..x.len() * 3 / 4];
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn crossings(x: &[f32]) -> usize {
        x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    }

    #[test]
    fn any_rate_comes_out_at_16_khz_as_loud_and_at_the_same_pitch() {
        for rate in [8_000, 16_000, 44_100, 48_000, 96_000] {
            let x = tone(440.0, rate, 4.0);
            let y = through(rate, &x, &x);
            assert!((y.len() as i64 - 64_000).abs() <= 3_200, "{rate}: {} samples", y.len());
            assert!((loudness(&y) - loudness(&x)).abs() < 0.01, "{rate}: {}", loudness(&y));
            let heard = crossings(&y[16_000..48_000]);
            assert!((heard as i32 - 880).abs() <= 2, "{rate}: {heard}");
        }
    }

    #[test]
    fn the_channels_are_mixed() {
        let (x, silence) = (tone(440.0, 48_000, 2.0), vec![0.0; 96_000]);
        assert!((loudness(&through(48_000, &x, &silence)) - loudness(&x) / 2.0).abs() < 0.01);
    }

    // Otherwise it would come back as a tone of 5 kHz.
    #[test]
    fn what_is_too_high_for_16_khz_is_left_out() {
        let x = tone(11_000.0, 48_000, 2.0);
        assert!(loudness(&through(48_000, &x, &x)) < 0.002);
    }

    #[test]
    fn a_microphone_that_is_not_there_cannot_be_opened() {
        for id in ["nonsense", "alsa:no-such-device"] {
            assert!(SystemMicrophones.open(Some(id), Box::new(|_| {})).is_err());
        }
    }

    // On a computer with a microphone:
    //   cargo test --features follow -- --ignored --nocapture the_microphone_here
    #[test]
    #[ignore]
    fn the_microphone_here_can_be_heard_and_closed() {
        for m in SystemMicrophones.list() {
            println!("{} ({})", m.name, m.id);
        }
        let (say, heard) = channel();
        let open = SystemMicrophones.open(None, Box::new(move |h| drop(say.send(h)))).unwrap();
        let mut sound = vec![];
        while sound.len() < 3 * RATE {
            match heard.recv_timeout(Duration::from_secs(10)).unwrap() {
                Heard::Audio(x) => sound.extend(x),
                Heard::Lost(why) => panic!("{why}"),
            }
        }
        drop(open);
        while heard.try_recv().is_ok() {}
        assert!(heard.recv().is_err(), "nothing more once it is closed");
        println!("{} samples, loudness {:.4}, {} crossings a second", sound.len(), loudness(&sound), crossings(&sound) * RATE / sound.len());
    }
}
