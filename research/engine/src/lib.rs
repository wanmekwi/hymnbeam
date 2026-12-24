//! Turns the last few seconds of sound into rough text with whisper.cpp.
//! Feed 16 kHz mono samples with [`Listener::feed`]; call [`Listener::hear`] about once a second.

use std::collections::VecDeque;
use std::path::Path;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperError,
    WhisperState,
};

pub const RATE: usize = 16_000;
/// One encoder position covers 20 ms.
const POSITIONS_PER_S: f32 = 50.0;

#[derive(Clone, Debug)]
pub struct Settings {
    pub window_s: f32,
    /// Encoder positions (1500 = the full 30 s). Must exceed `window_s * 50`.
    pub audio_ctx: i32,
    pub threads: i32,
    pub flash_attn: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { window_s: 6.0, audio_ctx: 384, threads: 2, flash_attn: true }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Heard {
    pub text: String,
    /// Mean probability of the text tokens, 0..1.
    pub confidence: f32,
    pub tokens: usize,
}

pub struct Listener {
    // `state` is declared first so it is dropped before the context it came from.
    state: WhisperState,
    ctx: WhisperContext,
    settings: Settings,
    ring: VecDeque<f32>,
}

impl Listener {
    pub fn open(model: &Path, settings: Settings) -> Result<Self, WhisperError> {
        assert!(
            settings.audio_ctx as f32 >= settings.window_s * POSITIONS_PER_S,
            "audio_ctx is shorter than the window"
        );
        whisper_rs::install_logging_hooks(); // silence whisper.cpp's own printing
        let mut p = WhisperContextParameters::default();
        p.use_gpu(false).flash_attn(settings.flash_attn);
        let ctx = WhisperContext::new_with_params(model, p)?;
        let state = ctx.create_state()?;
        Ok(Self { state, ctx, settings, ring: VecDeque::new() })
    }

    /// Append 16 kHz mono samples; only the last window is kept.
    pub fn feed(&mut self, samples: &[f32]) {
        self.ring.extend(samples);
        let keep = (self.settings.window_s * RATE as f32) as usize;
        let extra = self.ring.len().saturating_sub(keep);
        self.ring.drain(..extra);
    }

    /// Text for the current window. Blocks for one pass; call from a worker thread.
    pub fn hear(&mut self) -> Result<Heard, WhisperError> {
        self.hear_with_prompt("")
    }

    /// As [`hear`](Self::hear) with a prompt. For the experiment only.
    pub fn hear_with_prompt(&mut self, prompt: &str) -> Result<Heard, WhisperError> {
        let mut pcm: Vec<f32> = self.ring.iter().copied().collect();
        let peak = pcm.iter().fold(0f32, |m, v| m.max(v.abs()));
        if pcm.len() < RATE || peak < 1e-4 {
            return Ok(Heard::default());
        }
        pcm.iter_mut().for_each(|v| *v *= 0.9 / peak);

        let prompt_tokens = if prompt.is_empty() { vec![] } else { self.ctx.tokenize(prompt, 1024)? };
        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        p.set_n_threads(self.settings.threads);
        p.set_audio_ctx(self.settings.audio_ctx);
        p.set_language(Some("en"));
        p.set_no_context(true);
        p.set_no_timestamps(true);
        p.set_single_segment(true);
        p.set_temperature(0.0);
        p.set_temperature_inc(0.0); // no retries: they multiply the worst-case time
        // Bounds a runaway repeat. The busiest 6 s of the test singing held 16 words.
        p.set_max_tokens((self.settings.window_s * 4.0) as i32);
        p.set_suppress_nst(true); // no "[Music]", "♪"
        p.set_print_progress(false);
        p.set_print_special(false);
        p.set_print_realtime(false);
        p.set_print_timestamps(false);
        if !prompt_tokens.is_empty() {
            p.set_tokens(&prompt_tokens);
        }
        self.state.full(p, &pcm)?;

        let (mut text, mut sum, mut n) = (Vec::new(), 0f32, 0usize);
        let eot = self.ctx.token_eot();
        for s in self.state.as_iter() {
            text.extend_from_slice(s.to_bytes()?);
            for i in 0..s.n_tokens() {
                if let Some(t) = s.get_token(i).filter(|t| t.token_id() < eot) {
                    sum += t.token_probability();
                    n += 1;
                }
            }
        }
        Ok(Heard {
            text: trim_loops(&String::from_utf8_lossy(&text)),
            confidence: if n > 0 { sum / n as f32 } else { 0.0 },
            tokens: n,
        })
    }
}

/// A shortened encoder can make the decoder loop. Keeps two copies of any phrase of up to
/// eight words that repeats back to back; hymns do repeat a phrase twice.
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
