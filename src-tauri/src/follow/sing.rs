// Are people singing? Slides change only while they are.
//
// This is research/follow/sing.py in Rust: held notes, the four-a-second beat
// of speech, and its pauses, judged over the last four seconds. Loudness plays
// no part. The numbers in `SingSettings` were fitted there.

use std::collections::VecDeque;
use std::sync::Arc;

use realfft::{RealFftPlanner, RealToComplex};

const RATE: f64 = 16_000.0;
// Frames of 64 ms, 32 ms apart.
const N: usize = 1024;
const HOP: usize = 512;
// The bins looked at for held notes: 125 Hz to 3 kHz.
const LO: usize = 8;
const HI: usize = 192;
// Judges the last 4 s, every 256 ms.
const LONG: usize = 125;
const STEP: usize = 8;
// The bands looked at for the beat of speech, evenly spaced by ear, over the
// last 2 s; and which beats count (2.5 to 7 a second).
const EDGE: [usize; 17] = [8, 10, 13, 16, 20, 25, 32, 40, 51, 64, 80, 101, 127, 160, 202, 254, 320];
const BANDS: usize = EDGE.len() - 1;
const BEAT: usize = 64;
const BEATS: std::ops::RangeInclusive<usize> = 6..=14;

#[derive(Clone, Debug)]
pub struct SingSettings {
    // Probability needed to start and to stop, and for how many seconds.
    pub on: f64,
    pub off: f64,
    pub hold: (f64, f64),
    pub smooth: f64,
    pub floor: f64,
    // Many different words a second argue for speech: how strongly, beyond what.
    pub kr: f64,
    pub r0: f64,
    // Mean and spread of the three measures, and their weights after a constant.
    pub mu: [f64; 3],
    pub sd: [f64; 3],
    pub w: [f64; 4],
}

impl Default for SingSettings {
    fn default() -> Self {
        SingSettings {
            on: 0.8, off: 0.45, hold: (2.0, 2.0), smooth: 0.25, floor: 1e-4, kr: 5.0, r0: 1.4,
            mu: [0.2082, -2.8109, 0.3225],
            sd: [0.2178, 1.3328, 0.2213],
            w: [-1.5211, 1.0846, -0.6812, -1.4809],
        }
    }
}

struct Frame {
    // The share of the peaks' energy held for a quarter of a second, and the
    // log of all the energy.
    held: f32,
    energy: f32,
    bands: [f32; BANDS],
}

pub struct Sing {
    s: SingSettings,
    fft: Arc<dyn RealToComplex<f32>>,
    beat: Arc<dyn RealToComplex<f64>>,
    window: Vec<f32>,
    beat_window: Vec<f64>,
    buf: Vec<f32>,
    // For how many frames each frequency has held a peak.
    run: Vec<u32>,
    frames: VecDeque<Frame>,
    n: usize,
    pub p: f64,
    pub state: bool,
    since: Option<f64>,
}

fn hanning(n: usize) -> impl Iterator<Item = f64> {
    (0..n).map(move |i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / (n - 1) as f64).cos())
}

impl Sing {
    pub fn new(s: SingSettings) -> Self {
        Sing {
            s,
            fft: RealFftPlanner::new().plan_fft_forward(N),
            beat: RealFftPlanner::new().plan_fft_forward(BEAT),
            window: hanning(N).map(|x| x as f32).collect(),
            beat_window: hanning(BEAT).collect(),
            buf: vec![],
            run: vec![0; HI - LO],
            frames: VecDeque::with_capacity(LONG + 1),
            n: 0,
            p: 0.0,
            state: false,
            since: None,
        }
    }

    // `rate`: different words heard a second over the last 10 s, if known. It
    // can only argue against singing.
    pub fn push(&mut self, sound: &[f32], rate: Option<f64>) {
        self.buf.extend_from_slice(sound);
        let mut from = 0;
        while from + N <= self.buf.len() {
            let frame = self.frame(from);
            from += HOP;
            self.frames.push_back(frame);
            if self.frames.len() > LONG {
                self.frames.pop_front();
            }
            self.n += 1;
            if self.n % STEP == 0 && self.frames.len() == LONG {
                let t = (self.n * HOP + N - HOP) as f64 / RATE;
                let measures = self.judge();
                let recent = self.frames.iter().skip(LONG - 31).map(|f| f.energy.exp() as f64).sum::<f64>() / 31.0;
                self.decide(t, measures, recent.sqrt() / (N as f64 * 0.6) * 1.4, rate);
            }
        }
        self.buf.drain(..from);
    }

    fn frame(&mut self, from: usize) -> Frame {
        let mut x: Vec<f32> = self.buf[from..from + N].iter().zip(&self.window).map(|(x, w)| x * w).collect();
        let mut out = self.fft.make_output_vec();
        self.fft.process(&mut x, &mut out).expect("the lengths are the plan's own");
        let s: Vec<f32> = out.iter().map(|c| c.norm()).collect();
        let p = &s[LO..HI];
        let tot = p.iter().map(|x| x * x).sum::<f32>() + 1e-12;
        let mut run = vec![0; p.len()];
        let (mut held, mut peaks) = (0.0f32, 1e-12f32);
        for i in 2..p.len() - 2 {
            let e = p[i] * p[i];
            // A peak, standing out, that carries sound.
            if p[i] >= p[i - 1] && p[i] > p[i + 1] && p[i] > 1.6 * p[i - 2].min(p[i + 2]) && e > tot * 0.004 {
                run[i] = 1 + self.run[i - 1].max(self.run[i]).max(self.run[i + 1]);
                peaks += e;
                if run[i] >= 8 {
                    held += e;
                }
            }
        }
        self.run = run;
        let mut bands = [0.0; BANDS];
        for (b, edge) in bands.iter_mut().zip(EDGE.windows(2)) {
            *b = (s[edge[0]..edge[1]].iter().map(|x| x * x).sum::<f32>() + 1e-12).sqrt();
        }
        Frame { held: held / peaks, energy: tot.ln(), bands }
    }

    fn judge(&self) -> [f64; 3] {
        let mut beats = 0.0;
        for band in 0..BANDS {
            let b: Vec<f64> = self.frames.iter().skip(LONG - BEAT).map(|f| f.bands[band] as f64).collect();
            let mean = b.iter().sum::<f64>() / BEAT as f64 + 1e-9;
            let middle = b.iter().sum::<f64>() / BEAT as f64 / mean;
            let mut x: Vec<f64> = b.iter().zip(&self.beat_window).map(|(b, w)| (b / mean - middle) * w).collect();
            let mut out = self.beat.make_output_vec();
            self.beat.process(&mut x, &mut out).expect("the lengths are the plan's own");
            beats += out[BEATS].iter().map(|c| c.norm_sqr()).sum::<f64>();
        }
        let loud: Vec<f64> = self.frames.iter().map(|f| (f.energy as f64).exp().sqrt()).collect();
        let sum: f64 = loud.iter().sum();
        let held = self.frames.iter().zip(&loud).map(|(f, a)| f.held as f64 * a).sum::<f64>() / (sum + 1e-9);
        let quiet = loud.iter().filter(|&&a| a < 0.4 * sum / LONG as f64).count();
        [held, (beats / (BEAT * BEAT * BANDS) as f64 + 1e-6).ln(), quiet as f64 / LONG as f64]
    }

    fn decide(&mut self, t: f64, measures: [f64; 3], loud: f64, rate: Option<f64>) {
        let s = &self.s;
        let mut z = s.w[0] - rate.map_or(0.0, |r| s.kr * (r - s.r0).max(0.0));
        for i in 0..3 {
            z += (measures[i] - s.mu[i]) / s.sd[i] * s.w[i + 1];
        }
        let p = if loud > s.floor { 1.0 / (1.0 + (-z).exp()) } else { 0.0 };
        self.p += s.smooth * (p - self.p);
        let want = self.p > if self.state { s.off } else { s.on };
        if want == self.state {
            self.since = None;
            return;
        }
        let since = *self.since.get_or_insert(t);
        if t - since >= if want { s.hold.0 } else { s.hold.1 } {
            self.state = want;
            self.since = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A held chord with a little vibrato; and noise that comes and goes four
    // times a second, as syllables do.
    fn sung(i: usize) -> f32 {
        let t = i as f32 / 16_000.0;
        [220.0, 277.2, 329.6].iter().map(|f| (std::f32::consts::TAU * f * t).sin() * 0.1).sum()
    }
    fn spoken(i: usize) -> f32 {
        let noise = ((i as u32).wrapping_mul(2_654_435_761) >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
        let beat = (std::f32::consts::TAU * 4.0 * i as f32 / 16_000.0).sin().max(0.0);
        noise * beat * beat * 0.3
    }

    fn after(seconds: usize, sound: fn(usize) -> f32, sing: &mut Sing, rate: Option<f64>) -> bool {
        // In pieces, as a microphone brings it.
        let x: Vec<f32> = (0..seconds * 16_000).map(sound).collect();
        x.chunks(1_600).for_each(|x| sing.push(x, rate));
        sing.state
    }

    #[test]
    fn held_notes_are_singing_and_syllables_and_silence_are_not() {
        let mut sing = Sing::new(SingSettings::default());
        assert!(!after(3, sung, &mut sing, None), "not at once");
        assert!(after(9, sung, &mut sing, None));
        assert!(!after(12, spoken, &mut sing, None), "and it stops again");
        assert!(!after(10, |_| 0.0, &mut sing, None));
        assert!(!after(12, spoken, &mut Sing::new(SingSettings::default()), None));
    }

    #[test]
    fn many_different_words_argue_against_it() {
        assert!(!after(12, sung, &mut Sing::new(SingSettings::default()), Some(3.0)));
        assert!(after(12, sung, &mut Sing::new(SingSettings::default()), Some(1.0)));
    }
}
