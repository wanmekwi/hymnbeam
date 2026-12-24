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

impl Whisper {
    pub fn open(model: &Path) -> Result<Self, String> {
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
    use super::trim_loops;

    #[test]
    fn loops_are_cut_to_two_copies() {
        assert_eq!(trim_loops(" one two, one two. One two one two"), "one two, one two.");
        assert_eq!(trim_loops("no no no no"), "no no");
        assert_eq!(trim_loops("la di da la di da"), "la di da la di da");
    }
}
