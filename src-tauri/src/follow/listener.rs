// The last few seconds of sound into rough text, with whisper.cpp. The same as
// the bench's (research/engine/src/lib.rs), where its settings were chosen.
//
// The CPU settings whisper.cpp is built with are in src-tauri/.cargo/config.toml.

use std::path::Path;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

use super::microphone::RATE;

// Seconds listened to at a time.
pub const WINDOW: usize = 6;
// How much the encoder looks at: 50 a second, with some room, instead of the
// 1500 of a full 30 s. The model must be one trained for this.
const AUDIO_CTX: i32 = 384;

pub trait Listen: Send {
    fn hear(&mut self, sound: &[f32], threads: i32) -> Result<String, String>;
}

pub struct Whisper {
    // Declared first, so that it is dropped before the context it came from.
    state: WhisperState,
    _ctx: WhisperContext,
}

// Built for AVX and F16C (Intel and AMD since 2012 or so): without them it
// would crash the app.
pub fn runs_here() -> bool {
    #[cfg(target_arch = "x86_64")]
    return is_x86_feature_detected!("avx") && is_x86_feature_detected!("f16c");
    #[cfg(not(target_arch = "x86_64"))]
    return true;
}

// Processors with AVX2 and FMA (since 2013 to 2015) are given matrix kernels
// made for them; without the check they would crash older ones. See sgemm-avx2.cpp.
#[cfg(target_arch = "x86_64")]
fn choose_kernels(avx2: bool) {
    extern "C" {
        static hymnbeam_avx2: std::sync::atomic::AtomicI32;
    }
    // Sound: a plain int in C, only ever set here.
    unsafe { hymnbeam_avx2.store(avx2 as i32, std::sync::atomic::Ordering::Relaxed) }
}

#[cfg(target_arch = "x86_64")]
fn has_avx2() -> bool {
    is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma")
}

impl Whisper {
    pub fn open(model: &Path) -> Result<Self, String> {
        #[cfg(target_arch = "x86_64")]
        choose_kernels(has_avx2());
        whisper_rs::install_logging_hooks(); // silences whisper.cpp's own printing
        let mut p = WhisperContextParameters::default();
        p.use_gpu(false).flash_attn(true);
        let unreadable = |e| format!("The listening model could not be read ({e})");
        let ctx = WhisperContext::new_with_params(model, p).map_err(unreadable)?;
        let state = ctx.create_state().map_err(unreadable)?;
        Ok(Whisper { state, _ctx: ctx })
    }
}

impl Listen for Whisper {
    fn hear(&mut self, sound: &[f32], threads: i32) -> Result<String, String> {
        let peak = sound.iter().fold(0f32, |m, v| m.max(v.abs()));
        if sound.len() < RATE || peak < 1e-4 {
            return Ok(String::new());
        }
        let pcm: Vec<f32> = sound.iter().map(|v| v * 0.9 / peak).collect();

        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        p.set_n_threads(threads);
        p.set_audio_ctx(AUDIO_CTX);
        p.set_language(Some("en"));
        p.set_no_context(true);
        p.set_no_timestamps(true);
        p.set_single_segment(true);
        p.set_temperature(0.0);
        p.set_temperature_inc(0.0); // no retries: they multiply the worst-case time
        p.set_max_tokens(WINDOW as i32 * 4); // bounds a runaway repeat
        p.set_suppress_nst(true); // no "[Music]", "♪"
        p.set_print_progress(false);
        p.set_print_special(false);
        p.set_print_realtime(false);
        p.set_print_timestamps(false);
        self.state.full(p, &pcm).map_err(|e| e.to_string())?;

        let mut text = vec![];
        for s in self.state.as_iter() {
            text.extend_from_slice(s.to_bytes().map_err(|e| e.to_string())?);
        }
        Ok(trim_loops(&String::from_utf8_lossy(&text)))
    }
}

// A shortened encoder can make the decoder loop. Keeps two copies of any phrase
// of up to eight words that repeats back to back; hymns do repeat a phrase twice.
fn trim_loops(text: &str) -> String {
    let key = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let (mut words, mut keys): (Vec<&str>, Vec<String>) = (vec![], vec![]);
    for w in text.split_whitespace() {
        words.push(w);
        keys.push(key(w));
        let len = keys.len();
        if let Some(n) = (1..=8).find(|&n| {
            len >= 3 * n
                && keys[len - n..] == keys[len - 2 * n..len - n]
                && keys[len - n..] == keys[len - 3 * n..len - 2 * n]
        }) {
            words.truncate(len - n);
            keys.truncate(len - n);
        }
    }
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loops_are_cut_to_two_copies() {
        assert_eq!(trim_loops(" one two, one two. One two one two"), "one two, one two.");
        assert_eq!(trim_loops("no no no no"), "no no");
        assert_eq!(trim_loops("la di da la di da"), "la di da la di da");
    }

    // Run by tests/follow-speed.py, which fetches the models and the sound.
    //   FOLLOW_MODEL: the model, FOLLOW_SOUND: speech at 16 kHz, mono, 16 bit
    #[test]
    #[ignore]
    fn how_long_a_pass_takes_here() {
        let file = |name| std::path::PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} names a file")));
        let wav = std::fs::read(file("FOLLOW_SOUND")).unwrap();
        let data = wav.windows(4).position(|w| w == b"data").expect("a WAV file") + 8;
        let sound: Vec<f32> =
            wav[data..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        // Round and round, as it is short.
        let window = |second: usize| -> Vec<f32> {
            sound.iter().cycle().skip(second * RATE % sound.len()).take(WINDOW * RATE).copied().collect()
        };
        assert!(runs_here());
        let mut whisper = Whisper::open(&file("FOLLOW_MODEL")).unwrap();
        #[cfg(target_arch = "x86_64")]
        let kernels = if has_avx2() { vec!["AVX2", "AVX"] } else { vec!["AVX"] };
        #[cfg(not(target_arch = "x86_64"))]
        let kernels = ["the usual"];
        const PASSES: usize = 60;
        for threads in [2, 1] {
            let mut took = vec![vec![]; kernels.len()];
            let mut words = vec![0; kernels.len()];
            // The first few read the model in. Taking turns, so that whatever
            // else this computer is doing slows them all alike.
            for second in 0..PASSES + 3 {
                let window = window(second);
                for (i, name) in kernels.iter().enumerate() {
                    #[cfg(target_arch = "x86_64")]
                    choose_kernels(*name == "AVX2");
                    let began = std::time::Instant::now();
                    words[i] += whisper.hear(&window, threads).unwrap().split_whitespace().count();
                    let ms = began.elapsed().as_secs_f64() * 1e3;
                    // At once, so that a pass that never ends can be told from slow ones.
                    if second < 3 || ms > 2000.0 {
                        eprintln!("threads={threads} second={second} {name}: {ms:.0} ms");
                    }
                    if second >= 3 {
                        took[i].push(ms);
                    }
                }
            }
            for ((name, took), words) in kernels.iter().zip(&mut took).zip(words) {
                took.sort_by(f64::total_cmp);
                let words = words as f64 / (PASSES + 3) as f64;
                println!(
                    "PASS threads={threads} kernels={name:?} passes={PASSES} median={:.0} p95={:.0} most={:.0} words={words:.1}",
                    (took[PASSES / 2 - 1] + took[PASSES / 2]) / 2.0,
                    took[(PASSES * 95).div_ceil(100) - 1],
                    took[PASSES - 1],
                );
                assert!(words > 3.0, "it hears next to nothing: {words}");
            }
        }
    }
}
