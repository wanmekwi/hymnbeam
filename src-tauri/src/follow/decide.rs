// Which song is being sung, and which of its slides should be up? Rough text
// in, slide decisions out.
//
// This is research/follow/{match,follow,drive}.py in Rust, kept line for line
// where it can be so that the two can be compared (the parity test at the
// end) and so that settings found on the bench can be copied over: they are
// all in `Settings`, under the names they have there. A change of behaviour
// belongs in the Python first, where it can be scored against real services.
//
//   Library    every song's words and phrases, and how telling each one is
//   Lyrics     one song as a list of words, and how well heard words line up
//              with it
//   Track      where in the song: belief over slide, place in the slide and
//              how long a verse lasts
//   Spotter    which song
//   Decider    the live loop: one row of heard text in, a new slide out

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use super::sing::SingSettings;

#[derive(Clone, Debug)]
pub struct Settings {
    // drive.py, P0
    pub fade: f64,
    pub ffade: f64,
    pub bagw: f64,
    pub on: f64,
    pub ratio: f64,
    pub beat: f64,
    pub plus: f64,
    pub first: u32,
    pub next: u32,
    pub need: f64,
    pub vague: f64,
    pub over: f64,
    pub words: usize,
    pub jump: f64,
    pub back: f64,
    pub settle: f64,
    pub mute: f64,
    pub lead: f64,
    pub hold: f64,
    pub replay: usize,
    pub linger: f64,
    pub fast: usize,
    pub rest: f64,
    pub memo: f64,
    pub soon: f64,
    pub plan: f64,
    pub done: f64,
    // The less was understood of late, the surer a turn must be, up to `cap`.
    pub doubt: f64,
    pub cap: f64,
    // drive.py, run(): seconds from hearing to the slide being up
    pub lat: f64,
    // follow.py, T0
    pub dmean: f64,
    pub dsig: f64,
    pub alpha: f64,
    pub sig: f64,
    pub lag: f64,
    pub wait: f64,
    pub leak: f64,
    pub jit: f64,
    pub learn: f64,
    pub junk: f64,
    pub skip: f64,
    pub start: f64,
    pub jw: f64,
    pub top: f64,
    pub supp: f64,
    pub mix: f64,
    // sing.py, Sing()
    pub sing: SingSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            fade: 0.9, ffade: 0.75, bagw: 0.08, on: 5.0, ratio: 1.5, beat: 1.3, plus: 1.0, first: 2, next: 2,
            need: 0.42, vague: 0.42, over: 0.7, words: 2, jump: 0.9, back: 0.7, settle: 6.0, mute: 8.0,
            lead: 0.9, hold: 30.0, replay: 14, linger: 10.0, fast: 14, rest: 10.0, memo: 30.0, soon: 1.6,
            plan: 1.3, done: 1.3, doubt: 0.85, cap: 0.6, lat: 1.0,
            dmean: 27.0, dsig: 0.25, alpha: 0.6, sig: 0.07, lag: 1.2, wait: 0.08, leak: 0.004, jit: 0.6,
            learn: 0.5, junk: 0.4, skip: 0.3, start: 0.8, jw: 0.3, top: 0.4, supp: 0.45, mix: 0.07,
            sing: SingSettings::default(),
        }
    }
}

// ---- Words ------------------------------------------------------------------

// Lower case, letters only.
pub fn words(text: &str) -> Vec<String> {
    let mut clean = String::with_capacity(text.len());
    for c in text.to_lowercase().chars() {
        match c {
            'a'..='z' => clean.push(c),
            '\'' | '’' => {}
            _ => clean.push(' '),
        }
    }
    clean.split_whitespace().map(str::to_string).collect()
}

const FILL: &[&str] = &[
    "oh", "ooh", "o", "ah", "yeah", "yes", "hey", "amen", "hallelujah", "you", "uh", "whoa",
];

// The recogniser can get stuck: a phrase said more than three times over is
// taken as said twice.
pub fn dedup(mut h: Vec<String>) -> Vec<String> {
    for u in 1..=5 {
        let mut out = Vec::with_capacity(h.len());
        let mut i = 0;
        while i < h.len() {
            let mut r = 1;
            while i + (r + 1) * u <= h.len() && h[i..i + u] == h[i + r * u..i + (r + 1) * u] {
                r += 1;
            }
            if r > 3 {
                out.extend_from_slice(&h[i..i + u]);
                out.extend_from_slice(&h[i..i + u]);
                i += r * u;
            } else {
                out.push(h[i].clone());
                i += 1;
            }
        }
        h = out;
    }
    h
}

// Roughly how a word sounds.
fn key(word: &str) -> String {
    let mut once = String::new();
    let mut chars = word.chars().peekable();
    while let Some(c) = chars.next() {
        if chars.peek() == Some(&c) {
            chars.next();
        }
        once.push(c);
    }
    let w = once.replace("ph", "f").replace("gh", "").replace("ck", "k").replace("th", "0").replace("sh", "x");
    w.chars()
        .enumerate()
        .filter(|&(i, c)| i == 0 || !"aeiouyhw".contains(c))
        .map(|(_, c)| match c {
            'c' | 'z' => 's',
            'q' | 'g' => 'k',
            'd' => 't',
            'b' => 'p',
            'v' => 'f',
            c => c,
        })
        .collect()
}

fn edits(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut before = row[0];
        row[0] = i + 1;
        for (j, y) in b.bytes().enumerate() {
            let next = (before + (x != y) as usize).min(row[j + 1] + 1).min(row[j] + 1);
            before = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

// How alike two words are, spelled and sounded. The keys are passed in because
// a song's are worked out once.
fn similar(a: &str, ka: &str, b: &str, kb: &str) -> f64 {
    if a == b {
        return if a.len() > 2 { 1.0 } else { 0.6 };
    }
    let e = 1.0 - edits(a, b) as f64 / a.len().max(b.len()) as f64;
    let k = 1.0 - edits(ka, kb) as f64 / ka.len().max(kb.len()).max(1) as f64;
    let s = 0.5 * e + 0.5 * k;
    if s > 0.6 { s - 0.25 } else { -0.35 }
}

// ---- The library ------------------------------------------------------------

pub struct SongText {
    pub title: String,
    // (label, text)
    pub verses: Vec<(String, String)>,
}

// One, two or three words in a row, by number; NONE where there are fewer.
type Gram = [u32; 3];
const NONE: u32 = u32::MAX;

fn grams(w: &[u32]) -> HashSet<Gram> {
    let one = w.iter().map(|&a| [a, NONE, NONE]);
    let two = w.windows(2).map(|p| [p[0], p[1], NONE]);
    let three = w.windows(3).map(|p| [p[0], p[1], p[2]]);
    one.chain(two).chain(three).collect()
}

pub struct Library {
    pub songs: Vec<SongText>,
    numbers: HashMap<String, u32>,
    ids: HashMap<Gram, u32>,
    idf: Vec<f64>,
    // Which songs have each word or phrase, and which of them each song has.
    inv: Vec<Vec<u32>>,
    of: Vec<Vec<u32>>,
    norm: Vec<f64>,
    // The share of a song's words that other songs use too: breaks ties
    // between a song and its bilingual copy.
    plain: Vec<f64>,
}

impl Library {
    pub fn new(songs: Vec<SongText>) -> Self {
        let mut numbers: HashMap<String, u32> = HashMap::new();
        let mut ids: HashMap<Gram, u32> = HashMap::new();
        let mut inv: Vec<Vec<u32>> = vec![];
        let mut single: Vec<bool> = vec![];
        let mut of = vec![];
        for (i, song) in songs.iter().enumerate() {
            let w: Vec<u32> = song
                .verses
                .iter()
                .flat_map(|(_, text)| words(text))
                .map(|w| {
                    let next = numbers.len() as u32;
                    *numbers.entry(w).or_insert(next)
                })
                .collect();
            let mut has: Vec<u32> = grams(&w)
                .into_iter()
                .map(|g| {
                    let id = *ids.entry(g).or_insert_with(|| {
                        inv.push(vec![]);
                        single.push(g[1] == NONE);
                        inv.len() as u32 - 1
                    });
                    inv[id as usize].push(i as u32);
                    id
                })
                .collect();
            has.sort_unstable();
            of.push(has);
        }
        let n = songs.len() as f64;
        let idf = inv
            .iter()
            .zip(&single)
            .map(|(songs, &single)| (n / songs.len() as f64).ln() * if single { 1.0 } else { 1.5 })
            .collect();
        let singles = |has: &Vec<u32>| has.iter().filter(|&&g| single[g as usize]).count();
        let norm = of.iter().map(|has| (100.0 + singles(has) as f64).sqrt()).collect();
        let plain = of
            .iter()
            .map(|has| {
                let common = has.iter().filter(|&&g| single[g as usize] && inv[g as usize].len() >= 5).count();
                common as f64 / singles(has).max(1) as f64
            })
            .collect();
        Library { songs, numbers, ids, idf, inv, of, norm, plain }
    }

    // Song -> weight of the heard words and phrases it contains.
    fn bag(&self, h: &[String]) -> HashMap<usize, f64> {
        // A word no song has gets a number no phrase has.
        let w: Vec<u32> = h.iter().map(|w| self.numbers.get(w).copied().unwrap_or(NONE - 1)).collect();
        let mut heard: Vec<u32> = grams(&w).iter().filter_map(|g| self.ids.get(g).copied()).collect();
        heard.sort_unstable();
        let mut bag = HashMap::new();
        for g in heard {
            let idf = self.idf[g as usize];
            if idf > 1.5 {
                for &i in &self.inv[g as usize] {
                    *bag.entry(i as usize).or_insert(0.0) += idf / self.norm[i as usize] * 10.0;
                }
            }
        }
        bag
    }

    // The same or nearly the same song, twice in the library.
    fn twin(&self, a: usize, b: usize) -> bool {
        if a == b || self.songs[a].title.to_lowercase() == self.songs[b].title.to_lowercase() {
            return true;
        }
        let weight = |has: &mut dyn Iterator<Item = &u32>| has.map(|&g| self.idf[g as usize]).sum::<f64>();
        let shared = weight(&mut self.of[a].iter().filter(|g| self.of[b].binary_search(g).is_ok()));
        shared > 0.3 * weight(&mut self.of[a].iter()).min(weight(&mut self.of[b].iter()))
    }
}

// ---- One song's words -------------------------------------------------------

struct Lyrics {
    i: usize,
    words: Vec<String>,
    keys: Vec<String>,
    // The first and last word of each slide.
    start: Vec<usize>,
    end: Vec<usize>,
    // The choruses, and the rest (or, if there are only choruses, the last).
    ch: Vec<usize>,
    verses: Vec<usize>,
    vocab: HashSet<String>,
    // Rough place of every word in its slide: half by line, half by letters.
    f: Vec<f64>,
    // ln(slide -> next slide) / 4, for words heard across a turn.
    lj: Vec<f64>,
    // What each heard word is like, along the song. Kept because windows overlap.
    alike: HashMap<String, Vec<f64>>,
    last: Option<(Vec<String>, Vec<f64>)>,
}

impl Lyrics {
    fn new(i: usize, song: &SongText) -> Self {
        let slides = song.verses.len();
        let (mut all, mut start, mut end, mut f) = (vec![], vec![], vec![], vec![]);
        for (_, text) in &song.verses {
            start.push(all.len());
            let mut lines: Vec<Vec<String>> = text.split('\n').map(words).filter(|l| !l.is_empty()).collect();
            if lines.is_empty() {
                lines.push(vec![String::new()]);
            }
            let letters = |l: &Vec<String>| l.iter().map(|w| w.len() + 1).sum::<usize>();
            let total = lines.iter().map(letters).sum::<usize>() as f64;
            let count = lines.len() as f64;
            let mut c = 0;
            for (a, line) in lines.into_iter().enumerate() {
                let lt = letters(&line);
                let mut q = 0;
                for w in line {
                    q += w.len() + 1;
                    f.push(0.5 * (a as f64 + q as f64 / lt as f64) / count + 0.5 * (c + q) as f64 / total);
                    all.push(w);
                }
                c += lt;
            }
            end.push(all.len() - 1);
        }
        let is_chorus = |k: usize| song.verses[k].0.to_lowercase().contains("chorus");
        let ch: Vec<usize> = (0..slides).filter(|&k| is_chorus(k)).collect();
        let mut verses: Vec<usize> = (0..slides).filter(|&k| !is_chorus(k)).collect();
        if verses.is_empty() {
            verses.push(slides - 1);
        }
        let mut j = vec![0.02; slides * slides];
        for a in 0..slides {
            let row = &mut j[a * slides..(a + 1) * slides];
            row[a] += 0.25;
            if a + 1 < slides {
                row[a + 1] += 0.45;
            }
            if let Some(&first) = ch.first() {
                if ch.contains(&a) {
                    row.iter_mut().for_each(|x| *x += 0.12);
                } else {
                    row[first] += 0.6;
                }
            }
            let sum: f64 = row.iter().sum();
            row.iter_mut().for_each(|x| *x = (*x / sum).ln() * 0.25);
        }
        Lyrics {
            i,
            keys: all.iter().map(|w| key(w)).collect(),
            vocab: all.iter().cloned().collect(),
            words: all,
            start,
            end,
            ch,
            verses,
            f,
            lj: j,
            alike: HashMap::new(),
            last: None,
        }
    }

    fn slides(&self) -> usize {
        self.start.len()
    }

    // For each word of the song: how well do the heard words fit, if the last
    // of them was this one?
    fn ends(&mut self, h: &[String], s: &Settings) -> &[f64] {
        if self.last.as_ref().is_none_or(|(of, _)| of != h) {
            let p = self.line_up(h, s);
            self.last = Some((h.to_vec(), p));
        }
        &self.last.as_ref().unwrap().1
    }

    fn line_up(&mut self, h: &[String], s: &Settings) -> Vec<f64> {
        if self.alike.len() > 400 {
            self.alike.clear();
        }
        let (n, slides) = (self.words.len(), self.slides());
        let mut head = vec![false; n];
        self.start.iter().for_each(|&p| head[p] = true);
        let mut p = vec![0.0f64; n];
        for x in h {
            if !self.alike.contains_key(x) {
                let kx = key(x);
                let v = self.words.iter().zip(&self.keys).map(|(y, ky)| similar(x, &kx, y, ky)).collect();
                self.alike.insert(x.clone(), v);
            }
            let v = &self.alike[x];
            let mut before = vec![0.0; n];
            before[1..].copy_from_slice(&p[..n - 1]);
            for k in 0..slides {
                before[self.start[k]] =
                    (0..slides).map(|a| p[self.end[a]] + self.lj[a * slides + k]).fold(0.0, f64::max);
            }
            let mut q: Vec<f64> = (0..n).map(|i| (before[i] + v[i]).max(p[i] - s.junk).max(0.0)).collect();
            for _ in 0..2 {
                for i in (1..n).rev() {
                    if !head[i] {
                        q[i] = q[i].max(q[i - 1] - s.skip);
                    }
                }
            }
            p = q;
        }
        p
    }
}

// ---- Where in the song ------------------------------------------------------

// Steps per verse, and how many verse lengths are considered (8 to 50 s).
const NB: usize = 48;
const ND: usize = 37;
// Places the evidence is worked out for: from half a verse before its start,
// so that the delay of hearing can be taken off for each verse length.
const NX: usize = NB + NB / 2;

fn largest(v: &[f64]) -> usize {
    let mut at = 0;
    for (i, x) in v.iter().enumerate() {
        if *x > v[at] {
            at = i;
        }
    }
    at
}

fn median(v: &[f64]) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2.0 }
}

// Belief over (slide, how far through it, how long a verse lasts), plus a
// pause at each slide's end. Verses of a hymn share a tune, so the length
// learned from one predicts the next turn even when nothing is heard.
struct Track {
    lyrics: Lyrics,
    s: Arc<Settings>,
    dur: Vec<f64>,
    ln_dur: Vec<f64>,
    // How likely each verse length is before anything is heard.
    d0: Vec<f64>,
    // How a verse length carries over into the next slide.
    kern: Vec<f64>,
    // A one-line slide is sung over and over, so its words say little about
    // how far through it we are.
    sg: Vec<f64>,
    // [slide][place][length], and [slide][length] for the pauses.
    b: Vec<f64>,
    w8: Vec<f64>,
    lastv: Option<usize>,
    lengths: HashMap<usize, Vec<f64>>,
    // The slide believed in, since when, and whether its start was seen.
    at: Option<(usize, f64, bool)>,
    // Seconds since words of the slide believed in were heard.
    quiet: f64,
    clock: f64,
    // Words of slide `on` still to come after the last one heard, if heard well.
    on: usize,
    left: usize,
    // How well the words of the last 5 s or so fit this song at all.
    grip: f64,
}

impl Track {
    fn new(lyrics: Lyrics, s: Arc<Settings>) -> Self {
        let (from, to) = (8f64.ln(), 50f64.ln());
        let step = (to - from) / (ND - 1) as f64;
        let ln_dur_grid: Vec<f64> = (0..ND).map(|j| from + step * j as f64).collect();
        let dur: Vec<f64> = ln_dur_grid.iter().map(|x| x.exp()).collect();
        let ln_dur: Vec<f64> = dur.iter().map(|x| x.ln()).collect();
        let mut d0: Vec<f64> = dur.iter().map(|d| (-0.5 * ((d / s.dmean).ln() / s.dsig).powi(2)).exp()).collect();
        let sum: f64 = d0.iter().sum();
        d0.iter_mut().for_each(|d| *d /= sum);
        let mut kern = vec![0.0; ND * ND];
        for (l, row) in kern.chunks_mut(ND).enumerate() {
            for (m, x) in row.iter_mut().enumerate() {
                *x = (-0.5 * ((ln_dur[l] - ln_dur[m]) / (s.jit * (ln_dur[1] - ln_dur[0]))).powi(2)).exp();
            }
            let sum: f64 = row.iter().sum();
            row.iter_mut().for_each(|x| *x /= sum);
        }
        let slides = lyrics.slides();
        let sg = (0..slides).map(|k| if lyrics.end[k] - lyrics.start[k] >= 10 { s.sig } else { 0.35 }).collect();
        let mut track = Track {
            b: vec![(1.0 - s.start) / slides as f64 / NB as f64; slides * NB * ND],
            w8: vec![0.0; slides * ND],
            lyrics, s, dur, ln_dur, d0, kern, sg,
            lastv: None, lengths: HashMap::new(), at: None, quiet: 0.0, clock: 0.0, on: 0, left: 0, grip: 0.0,
        };
        for row in track.b.chunks_mut(ND) {
            row.iter_mut().zip(&track.d0).for_each(|(b, d)| *b *= d);
        }
        let d0 = track.d0.clone();
        track.begin_again(0.4, 0.6, track.s.start, &d0);
        let sum: f64 = track.b.iter().sum();
        track.b.iter_mut().for_each(|b| *b /= sum);
        track
    }

    // `weight` of belief to the slides' beginnings: `each` shared among them
    // all, and `first` more to the first.
    fn begin_again(&mut self, each: f64, first: f64, weight: f64, lengths: &[f64]) {
        let slides = self.lyrics.slides();
        for k in 0..slides {
            let share = each / slides as f64 + if k == 0 { first } else { 0.0 };
            for j in 0..ND {
                self.b[k * NB * ND + j] += weight * share * lengths[j];
            }
        }
    }

    // How likely each verse length is now, whatever the slide.
    fn by_length(&self) -> Vec<f64> {
        let mut z = vec![0.0; ND];
        for row in self.b.chunks(ND).chain(self.w8.chunks(ND)) {
            z.iter_mut().zip(row).for_each(|(z, x)| *z += x);
        }
        z
    }

    // The music stopped: most likely it starts again at the top, else goes on
    // from about here.
    fn restart(&mut self) {
        let keep = 0.35;
        let mut z = self.by_length();
        let sum: f64 = z.iter().sum();
        z.iter_mut().for_each(|x| *x /= sum);
        self.b.iter_mut().chain(self.w8.iter_mut()).for_each(|x| *x *= keep);
        self.begin_again(0.3, 0.7, 1.0 - keep, &z);
        self.at = None;
    }

    // Next-slide odds, [slide][next], given the last verse sung.
    fn order(&self) -> Vec<f64> {
        let (n, v, ch) = (self.lyrics.slides(), self.lastv, &self.lyrics.ch);
        let mut j = vec![0.02 / n as f64; n * n];
        for a in 0..n {
            let row = &mut j[a * n..(a + 1) * n];
            if !ch.is_empty() && !ch.contains(&a) {
                row[*ch.iter().find(|&&c| c > a).unwrap_or(&ch[ch.len() - 1])] += 0.75;
                row[a] += 0.08;
                if a + 1 < n {
                    row[a + 1] += 0.1;
                }
            } else if !ch.is_empty() {
                row[a] += 0.25;
                if let Some(next) = (v.map_or(0, |v| v + 1)..n).find(|k| !ch.contains(k)) {
                    row[next] += 0.5;
                }
                if let Some(v) = v {
                    row[v] += 0.08;
                }
                (0..n).filter(|k| !ch.contains(k)).for_each(|k| row[k] += 0.12 / n as f64);
            } else {
                row[a] += 0.15;
                row[0] += 0.1;
                if a + 1 < n {
                    row[a + 1] += 0.7;
                } else {
                    row[0] += self.s.top;
                }
            }
            let sum: f64 = row.iter().sum();
            row.iter_mut().for_each(|x| *x /= sum);
        }
        j
    }

    // The verse length carried into slide `k`: mostly unchanged.
    fn carry(&self, k: usize, d: &[f64]) -> Vec<f64> {
        let mut o = vec![0.0; ND];
        for (l, x) in d.iter().enumerate().filter(|(_, x)| **x != 0.0) {
            o.iter_mut().zip(&self.kern[l * ND..(l + 1) * ND]).for_each(|(o, w)| *o += x * w);
        }
        let m: f64 = o.iter().sum();
        o.iter_mut().zip(&self.d0).for_each(|(o, d)| *o = (1.0 - self.s.mix) * *o + self.s.mix * m * d);
        if let Some(seen) = self.lengths.get(&k) {
            let (mid, step) = (median(seen).ln(), self.ln_dur[1] - self.ln_dur[0]);
            let mut g: Vec<f64> = self.ln_dur.iter().map(|l| (-0.5 * ((l - mid) / step).powi(2)).exp()).collect();
            let sum: f64 = g.iter().sum();
            g.iter_mut().for_each(|g| *g /= sum);
            o.iter_mut().zip(&g).for_each(|(o, g)| *o = (1.0 - self.s.learn) * *o + self.s.learn * m * g);
        }
        o
    }

    fn advance(&mut self, mut dt: f64, turn: bool) {
        while dt > 4.0 {
            self.advance(4.0, turn);
            dt -= 4.0;
        }
        let n = self.lyrics.slides();
        let at = |k: usize, p: usize, j: usize| (k * NB + p) * ND + j;
        // Everyone moves on: inside the slide, or past its end.
        let mut nb = vec![0.0; n * NB * ND];
        let mut over = vec![0.0; n * NB * ND];
        for j in 0..ND {
            let r = dt * NB as f64 / self.dur[j];
            let whole = r as usize;
            for (shift, w) in [(whole, 1.0 - r + whole as f64), (whole + 1, r - whole as f64)] {
                for k in 0..n {
                    for p in 0..NB {
                        let q = p + shift;
                        if q < NB {
                            nb[at(k, q, j)] += self.b[at(k, p, j)] * w;
                        } else if q < 2 * NB {
                            over[at(k, q - NB, j)] += self.b[at(k, p, j)] * w;
                        }
                    }
                }
            }
        }
        let order = self.order();
        let into = |from: &dyn Fn(usize, usize) -> f64, k: usize| -> Vec<f64> {
            (0..ND).map(|j| (0..n).map(|a| order[a * n + k] * from(a, j)).sum()).collect()
        };
        let mut waiting = self.w8.clone();
        for k in 0..n {
            for j in 0..ND {
                let gone: f64 = (0..NB).map(|p| over[at(k, p, j)]).sum();
                waiting[k * ND + j] += gone * if turn { self.s.wait } else { 1.0 };
            }
        }
        if turn {
            // Out of the pauses, and straight across from the ends.
            let leaving = 1.0 - (-dt / 2.0).exp();
            let reach = NB.min((dt * NB as f64 / self.dur[0]) as usize + 2);
            for k in 0..n {
                let out = self.carry(k, &into(&|a, j| waiting[a * ND + j] * leaving, k));
                (0..ND).for_each(|j| nb[at(k, 0, j)] += out[j]);
                for p in 0..reach {
                    let across = self.carry(k, &into(&|a, j| over[at(a, p, j)] * (1.0 - self.s.wait), k));
                    (0..ND).for_each(|j| nb[at(k, p, j)] += across[j]);
                }
            }
            waiting.iter_mut().for_each(|w| *w *= 1.0 - leaving);
        }
        self.b = nb;
        self.w8 = waiting;
        // A little belief leaks everywhere, half of it to the beginnings.
        let l = self.s.leak * dt;
        let tot = self.by_length();
        self.b.iter_mut().chain(self.w8.iter_mut()).for_each(|x| *x *= 1.0 - l);
        for k in 0..n {
            for p in 0..NB {
                let share = 0.5 * l / n as f64 * (if p == 0 { 1.0 } else { 0.0 } + 1.0 / NB as f64);
                (0..ND).for_each(|j| self.b[at(k, p, j)] += share * tot[j]);
            }
        }
    }

    // One window of heard text, `dt` seconds after the last. `turn`: whether
    // the slide may change.
    fn hear(&mut self, text: &str, dt: f64, turn: bool) {
        self.advance(dt, turn);
        let s = self.s.clone();
        let n = self.lyrics.slides();
        let known = words(text)
            .into_iter()
            .filter(|w| !FILL.contains(&w.as_str()) || self.lyrics.vocab.contains(w))
            .collect();
        let mut h = dedup(known);
        h.drain(..h.len().saturating_sub(16));
        let e = if h.len() >= 2 { self.lyrics.ends(&h, &s).to_vec() } else { vec![] };
        if h.len() >= 2 {
            self.weigh(&e, dt);
        }
        let fits = e.iter().copied().reduce(f64::max).unwrap_or(0.0) / h.len().max(3) as f64;
        let keep = 0.8f64.powf(dt);
        self.grip = keep * self.grip + (1.0 - keep) * fits;
        let q = self.slides();
        let k = largest(&q);
        let own = e.get(self.lyrics.start[k]..=self.lyrics.end[k]).map(|e| (e, e.iter().fold(f64::MIN, |a, &b| a.max(b))));
        self.on = k;
        self.left = 0;
        match own {
            Some((e, most)) if most / h.len().max(3) as f64 > s.supp => {
                self.left = e.len() - 1 - e.iter().rposition(|&x| x >= most - 0.3).unwrap_or(0);
                self.quiet = 0.0;
            }
            _ => self.quiet += dt,
        }
        self.clock += dt;
        if q[k] > 0.8 && !self.lyrics.ch.contains(&k) {
            self.lastv = Some(k);
        }
        // Belief moved to another slide: note how long the last one took.
        if self.at.is_none_or(|(on, _, _)| on != k) && q[k] > 0.5 {
            if let Some((on, since, true)) = self.at {
                let took = self.clock - since;
                if self.dur[0] < took && took < self.dur[ND - 1] {
                    self.lengths.entry(on).or_default().push(took);
                }
            }
            self.at = Some((k, self.clock, self.at.is_some()));
        }
        debug_assert_eq!(q.len(), n);
    }

    // What the heard words say about the place.
    fn weigh(&mut self, e: &[f64], dt: f64) {
        let n = self.lyrics.slides();
        let place = |x: usize| (x as f64 - (NB / 2) as f64 + 0.5) / NB as f64;
        let evidence = |k: usize, x: f64| {
            (self.lyrics.start[k]..=self.lyrics.end[k])
                .map(|p| e[p] - 0.5 * ((x - self.lyrics.f[p]) / self.sg[k]).powi(2))
                .fold(f64::MIN, f64::max)
        };
        let here: Vec<f64> = (0..n * NX).map(|i| evidence(i / NX, place(i % NX))).collect();
        // Just after a turn the words heard are still the last slide's: that
        // is no evidence against the turn.
        let tail: Vec<f64> = (0..n * NX).map(|i| evidence(i / NX, 1.0 + place(i % NX))).collect();
        let ln_order: Vec<f64> = self.order().iter().map(|x| self.s.jw * x.ln()).collect();
        let mut l = here;
        for k in 0..n {
            for x in 0..NX {
                let best = (0..n).map(|a| tail[a * NX + x] + ln_order[a * n + k]).fold(f64::MIN, f64::max);
                l[k * NX + x] = l[k * NX + x].max(best);
            }
        }
        let m = l.iter().fold(0.0f64, |a, &b| a.max(b));
        l.iter_mut().for_each(|x| *x = x.max(0.0));
        let g = self.s.alpha * dt.min(1.0);
        for j in 0..ND {
            // Evidence by place heard -> by place now: the same delay is a
            // larger share of a short verse.
            let late = self.s.lag * NB as f64 / self.dur[j];
            for p in 0..NB {
                let x = (p + NB / 2) as f64 - late;
                let i = (x as i64).clamp(0, NX as i64 - 2) as usize;
                let w = x - i as f64;
                for k in 0..n {
                    let l = l[k * NX + i] * (1.0 - w) + l[k * NX + i + 1] * w;
                    self.b[(k * NB + p) * ND + j] *= (g * (l - m)).exp();
                }
            }
        }
        for k in 0..n {
            let ended = (e[self.lyrics.end[k]] - 0.3).max(0.0);
            self.w8[k * ND..(k + 1) * ND].iter_mut().for_each(|w| *w *= (g * (ended - m)).exp());
        }
        let z: f64 = self.b.iter().sum::<f64>() + self.w8.iter().sum::<f64>();
        self.b.iter_mut().chain(self.w8.iter_mut()).for_each(|x| *x /= z);
    }

    // Belief in each slide.
    fn slides(&self) -> Vec<f64> {
        (0..self.lyrics.slides())
            .map(|k| {
                self.b[k * NB * ND..(k + 1) * NB * ND].iter().sum::<f64>()
                    + self.w8[k * ND..(k + 1) * ND].iter().sum::<f64>()
            })
            .collect()
    }

    // And in `lat` seconds. `turn` None: nobody is singing, so nothing moves.
    fn ahead(&mut self, lat: f64, turn: Option<bool>) -> Vec<f64> {
        let mut q = if let Some(turn) = turn {
            let (b, w8) = (self.b.clone(), self.w8.clone());
            self.advance(lat, turn);
            let q = self.slides();
            (self.b, self.w8) = (b, w8);
            q
        } else {
            self.slides()
        };
        let sum: f64 = q.iter().sum();
        q.iter_mut().for_each(|x| *x /= sum);
        q
    }
}

// ---- Which song -------------------------------------------------------------

// Word overlap picks a few candidates; lining the heard words up with each
// one's lyrics decides. Two memories: a slow one (`sure`) to be sure of a
// song, a fast one (`fast`) to notice that a new one has begun.
struct Spotter {
    s: Arc<Settings>,
    library: Arc<Library>,
    // The order of service, and how far along it is.
    plan: Vec<usize>,
    pos: Option<usize>,
    sung: HashSet<usize>,
    // The song that is up has had its last verse; this is talk, not singing.
    done: bool,
    talk: bool,
    near: HashMap<usize, f64>,
    sure: HashMap<usize, f64>,
    fast: HashMap<usize, f64>,
    lyrics: HashMap<usize, Lyrics>,
    n: u32,
    who: Option<usize>,
}

impl Spotter {
    fn new(library: Arc<Library>, s: Arc<Settings>, plan: Vec<usize>) -> Self {
        Spotter {
            s, library, plan, pos: None, sung: HashSet::new(), done: false, talk: false,
            near: HashMap::new(), sure: HashMap::new(), fast: HashMap::new(), lyrics: HashMap::new(),
            n: 0, who: None,
        }
    }

    // The order of service makes a song likelier, never certain; songs not on
    // it keep their usual odds.
    fn odds(&self, i: usize) -> f64 {
        if self.talk || self.sung.contains(&i) || !self.plan.contains(&i) {
            return 1.0;
        }
        let next = self.plan[self.pos.map_or(0, |p| p + 1)..].iter().find(|i| !self.sung.contains(i));
        if next == Some(&i) {
            self.s.soon * if self.done { self.s.done } else { 1.0 }
        } else {
            self.s.plan
        }
    }

    fn found(&mut self, i: usize) {
        self.sung.insert(i);
        self.pos = self.plan.iter().position(|&p| p == i).or(self.pos);
    }

    fn hear(&mut self, h: &[String], dt: f64, cur: Option<usize>) -> Option<usize> {
        let s = self.s.clone();
        for (memory, fade) in [(&mut self.near, s.fade), (&mut self.sure, s.fade), (&mut self.fast, s.ffade)] {
            let f = fade.powf(dt);
            memory.retain(|_, v| {
                *v *= f;
                *v >= 0.01
            });
        }
        let bag = if h.len() >= 3 { self.library.bag(h) } else { HashMap::new() };
        for (&i, v) in &bag {
            *self.near.entry(i).or_insert(0.0) += 0.25 * v;
        }
        let mut near: Vec<(usize, f64)> = self.near.iter().map(|(&i, &v)| (i, v)).collect();
        near.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut top: Vec<usize> = near.iter().take(6).map(|x| x.0).collect();
        for i in cur.into_iter().chain(self.plan.iter().copied()) {
            if !top.contains(&i) {
                top.push(i);
            }
        }
        // They are quick to make again.
        if self.lyrics.len() > 64 {
            self.lyrics.retain(|i, _| top.contains(i));
        }
        for &i in &top {
            let song = &self.library.songs[i];
            let lyrics = self.lyrics.entry(i).or_insert_with(|| Lyrics::new(i, song));
            let x: Vec<String> =
                h.iter().filter(|w| !FILL.contains(&w.as_str()) || lyrics.vocab.contains(*w)).cloned().collect();
            if x.len() > 1 {
                let best = lyrics.ends(&x, &s).iter().fold(f64::MIN, |a, &b| a.max(b));
                let e = 0.3 * (best - 0.8).max(0.0) + 0.25 * s.bagw * bag.get(&i).copied().unwrap_or(0.0);
                *self.sure.entry(i).or_insert(0.0) += e;
                *self.fast.entry(i).or_insert(0.0) += e;
            }
        }
        if top.is_empty() {
            return None;
        }
        let of = |memory: &HashMap<usize, f64>, i: usize| memory.get(&i).copied().unwrap_or(0.0);
        let memory = if cur.is_none() { &self.sure } else { &self.fast };
        let score: Vec<f64> = top.iter().map(|&i| of(memory, i) * self.odds(i)).collect();
        let judged: Vec<f64> =
            top.iter().zip(&score).map(|(&i, v)| v * (0.8 + 0.2 * self.library.plain[i])).collect();
        let best = largest(&judged);
        let (a, v) = (top[best], score[best]);
        let alt = top
            .iter()
            .zip(&score)
            .filter(|(&i, _)| i != a && !self.library.twin(i, a))
            .map(|(_, &v)| v)
            .reduce(f64::max)
            .unwrap_or(0.0);
        let sure = of(&self.sure, a) * self.odds(a);
        let ok = match cur {
            None => sure > s.on && v > s.ratio * alt,
            Some(cur) => a != cur && sure > 0.8 * s.on && v > s.beat * alt.max(of(&self.fast, cur)) + s.plus,
        };
        self.n = if ok && Some(a) == self.who { self.n + 1 } else { ok as u32 };
        self.who = Some(a);
        (ok && self.n >= if cur.is_none() { s.first } else { s.next }).then_some(a)
    }
}

// ---- The live loop ----------------------------------------------------------

// What was heard in the last few seconds, up to `t`.
#[derive(Clone, Debug)]
pub struct Row {
    pub t: f64,
    pub text: String,
    // Loudness of the window, and how sure the recogniser is that it held no
    // voice, if it said.
    pub rms: f64,
    pub ns: Option<f64>,
    // Whether people are singing (sing.rs).
    pub sing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slide {
    // Places in the library, and among the song's verses.
    pub song: usize,
    pub verse: usize,
    pub p: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    // Another slide should go up.
    pub turned: Option<Slide>,
    // The slide that is up is the one believed in now.
    pub sure: bool,
    // Its words are what is being sung at this moment.
    pub heard: bool,
}

pub struct Decider {
    s: Arc<Settings>,
    library: Arc<Library>,
    sp: Spotter,
    cur: Option<Track>,
    // A song named in talk, and when.
    told: Option<(usize, f64)>,
    shown: Option<(usize, usize)>,
    before: Option<(usize, usize)>,
    turned: f64,
    last: Option<f64>,
    hist: VecDeque<(String, f64)>,
    loud: f64,
    still: f64,
    mute: f64,
    turn: Option<bool>,
    seen: HashSet<usize>,
    pace: VecDeque<usize>,
    off: f64,
    on: f64,
}

impl Decider {
    // `plan`: the songs of the order of service, if known (places in the library).
    pub fn new(library: Arc<Library>, s: Settings, plan: Vec<usize>) -> Self {
        let s = Arc::new(s);
        Decider {
            sp: Spotter::new(library.clone(), s.clone(), plan),
            off: s.rest,
            s, library, cur: None, told: None, shown: None, before: None, turned: 0.0, last: None,
            hist: VecDeque::new(), loud: 0.0, still: 0.0, mute: 0.0, turn: None, seen: HashSet::new(),
            pace: VecDeque::new(), on: 0.0,
        }
    }

    pub fn step(&mut self, d: &Row) -> Step {
        let s = self.s.clone();
        let t = d.t;
        if self.last.is_some_and(|last| t - last > 20.0) {
            self.cur = None;
            self.hist.clear();
            self.loud = 0.0;
            self.off = s.rest;
            let mut sp = Spotter::new(self.library.clone(), s.clone(), std::mem::take(&mut self.sp.plan));
            sp.pos = self.sp.pos;
            sp.sung = std::mem::take(&mut self.sp.sung);
            self.sp = sp;
        }
        let dt = self.last.map_or(1.0, |last| (t - last).min(10.0));
        self.last = Some(t);
        self.loud = d.rms.max(self.loud * 0.995f64.powf(dt));
        self.still = if d.rms < 0.12 * self.loud { self.still + dt } else { 0.0 };
        // The ear says: music but no voice.
        self.mute = if d.ns.unwrap_or(0.0) > 0.75 { self.mute + dt } else { 0.0 };
        (self.on, self.off) = if d.sing { (self.on + dt, 0.0) } else { (0.0, self.off + dt) };
        let on = self.on > 0.0;
        // Piano under talk passes for singing, but talk brings more words:
        // then the order of service has no say.
        let h = dedup(words(&d.text));
        self.pace.push_back(h.len());
        if self.pace.len() > 8 {
            self.pace.pop_front();
        }
        self.sp.talk = !on || self.pace.iter().any(|&n| n >= s.fast);
        // Short drops of the singing inside a song we follow do not count.
        let singing = on || (self.cur.is_some() && self.off <= s.linger);
        let last_verse = |cur: &Track| *cur.lyrics.verses.last().unwrap();
        // The last verse has been up: the next planned song may follow.
        self.sp.done = self.cur.as_ref().is_some_and(|c| self.seen.contains(&last_verse(c)));
        let cur = self.cur.as_ref().map(|c| c.lyrics.i);
        let mut i = self.sp.hear(&h, dt, cur);
        if let (Some(named), false) = (i, on) {
            // Named in talk: remember it, show nothing.
            self.told = Some((named, t));
            i = None;
        }
        let mut fresh = false;
        if let (Some((named, at)), true) = (self.told, on) {
            fresh = i.is_none_or(|i| i == named) && t - at < s.memo && cur != Some(named);
            if fresh {
                i = Some(named);
            }
            self.told = None;
        }
        if let Some(i) = i.filter(|&i| cur != Some(i)) {
            let mut track = Track::new(Lyrics::new(i, &self.library.songs[i]), s.clone());
            self.sp.found(i);
            self.seen.clear();
            if fresh {
                // Announced, not heard yet: wait at the top for its words.
                track.quiet = 99.0;
            } else {
                self.hist.iter().for_each(|(text, dt)| track.hear(text, *dt, true));
            }
            self.cur = Some(track);
        }
        self.hist.push_back((d.text.clone(), dt));
        if self.hist.len() > s.replay {
            self.hist.pop_front();
        }
        let Some(cur) = &mut self.cur else { return Step::default() };
        if self.still >= 3.0 || !singing {
            // Nobody is singing, so nothing moves.
            if self.turn.is_some() {
                cur.restart();
            }
            self.turn = None;
        } else {
            let turn = cur.quiet < s.hold && self.mute < s.mute;
            self.turn = Some(turn);
            cur.hear(&d.text, dt, turn);
        }
        if !singing {
            return Step::default();
        }
        let heard = on && cur.quiet == 0.0;
        let pr = cur.ahead(s.lat + s.lead, self.turn);
        let k = largest(&pr);
        let new = (cur.lyrics.i, k);
        let mut need = s.need;
        if let Some((_, up)) = self.shown.filter(|x| x.0 == cur.lyrics.i) {
            // The usual next slide needs little proof, an unclear order more,
            // a jump most.
            let o = cur.order()[up * cur.lyrics.slides() + k];
            need = if o > 0.65 { s.need } else if o >= 0.3 { s.vague } else { s.jump };
            if self.seen.contains(&last_verse(cur)) && !cur.lyrics.ch.contains(&k) {
                need = need.max(s.over); // all verses sung: it may just end
            }
            if cur.on == up && up != k && cur.left >= s.words {
                need = 2.0; // words well before the end of this slide were just heard
            }
            // Words that fit this song badly make a turn mostly a guess: hold still.
            need = need.max(s.cap.min(s.doubt - cur.grip));
        }
        if Some(new) == self.before && t - self.turned < s.settle {
            need = need.max(s.back); // no flapping
        }
        if Some(new) != self.shown && pr[k] > need {
            self.before = self.shown;
            self.shown = Some(new);
            self.turned = t;
            self.seen.insert(k);
            return Step { turned: Some(Slide { song: new.0, verse: k, p: pr[k] }), sure: true, heard };
        }
        Step { turned: None, sure: Some(new) == self.shown, heard }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    // Songs made up for these tests.
    pub fn songs() -> Vec<SongText> {
        let song = |title: &str, verses: &[(&str, &str)]| SongText {
            title: title.into(),
            verses: verses.iter().map(|(l, t)| (l.to_string(), t.to_string())).collect(),
        };
        let mut all = vec![
            song("The lantern on the harbour wall", &[
                ("Verse 1", "A lantern on the harbour wall\nIs burning through the rain\nIt calls the weary fishing boats\nTo find their way again"),
                ("Chorus", "Shine on, shine on, thou steady flame\nTill every sail is furled\nShine on, shine on, and guide us home\nFrom corners of the world"),
                ("Verse 2", "The keeper climbs the winding stair\nWith oil and careful hand\nHe trims the wick at eventide\nFor strangers off the land"),
                ("Verse 3", "When morning breaks on silver tide\nAnd storms have lost their voice\nThe children running down the quay\nWill see them and rejoice"),
            ]),
            song("Seven sparrows", &[
                ("Verse 1", "Seven sparrows in the barley\nNot a barn and not a store\nYet the farmer scatters plenty\nBy the open kitchen door"),
                ("Verse 2", "Seven lilies by the river\nNever learned to spin or sew\nYet no weaver in the city\nMade a garment half as slow"),
            ]),
        ];
        // Others, so that a word can be rare.
        for (i, w) in ["copper", "velvet", "maple", "thunder", "pepper", "marble", "willow", "ginger", "saddle", "candle"].iter().enumerate() {
            all.push(song(&format!("Filler {i}"), &[("Verse 1", &format!("The {w} and the {w} went\nTo find the {w} on the land and home"))]));
        }
        all
    }

    pub fn library() -> Arc<Library> {
        Arc::new(Library::new(songs()))
    }

    // Sung at a steady pace: each window holds the words of its last 6 s.
    pub fn sung(library: &Library, song: usize, order: &[usize], per_verse: f64, from: f64) -> Vec<Row> {
        let mut timed: Vec<(f64, String)> = vec![];
        for (n, &k) in order.iter().enumerate() {
            let w = words(&library.songs[song].verses[k].1);
            for (i, x) in w.iter().enumerate() {
                timed.push((from + (n as f64 + (i as f64 + 1.0) / w.len() as f64) * per_verse, x.clone()));
            }
        }
        (1..=(order.len() as f64 * per_verse) as usize)
            .map(|i| {
                let t = from + i as f64;
                let heard: Vec<&str> =
                    timed.iter().filter(|(at, _)| *at <= t && *at > t - 6.0).map(|(_, w)| w.as_str()).collect();
                Row { t, text: heard.join(" "), rms: 0.1, ns: Some(0.1), sing: true }
            })
            .collect()
    }

    fn run(d: &mut Decider, rows: &[Row]) -> Vec<(f64, usize, usize)> {
        rows.iter().filter_map(|r| d.step(r).turned.map(|s| (r.t, s.song, s.verse))).collect()
    }

    #[test]
    fn words_are_compared_as_they_sound() {
        assert_eq!(words("Can’t you, O Lord?\nDon't"), ["cant", "you", "o", "lord", "dont"]);
        assert_eq!(key("laughter"), key("lauter"));
        assert_eq!(edits("kitten", "sitting"), 3);
        let like = |a: &str, b: &str| similar(a, &key(a), b, &key(b));
        assert_eq!(like("grace", "grace"), 1.0);
        assert_eq!(like("on", "on"), 0.6);
        assert!(like("harbour", "harbor") > 0.4);
        assert_eq!(like("harbour", "sparrow"), -0.35);
        let say = |s: &str| words(s);
        assert_eq!(dedup(say("go go go go go home")), say("go go home"));
        assert_eq!(dedup(say("go home go home go home")), say("go home go home go home"));
        assert_eq!(dedup(say("go home go home go home go home now")), say("go home go home now"));
    }

    // The next slide goes up a little before the last words of this one, so
    // the end of what was sung is left off.
    fn all_but_the_end(rows: &[Row]) -> &[Row] {
        &rows[..rows.len() - 4]
    }

    #[test]
    fn a_song_is_found_and_followed_through_verse_and_chorus() {
        let library = library();
        let rows = sung(&library, 0, &[0, 1, 2, 1, 3], 25.0, 0.0);
        let turns = run(&mut Decider::new(library, Settings::default(), vec![]), all_but_the_end(&rows));
        assert_eq!(turns.iter().map(|t| (t.1, t.2)).collect::<Vec<_>>(), [(0, 0), (0, 1), (0, 2), (0, 1), (0, 3)]);
        for (n, turn) in turns.iter().enumerate().skip(1) {
            assert!((turn.0 - n as f64 * 25.0).abs() <= 4.0, "slide {} at {}", n, turn.0);
        }
    }

    #[test]
    fn the_next_song_takes_over_from_the_last() {
        let library = library();
        let mut rows = sung(&library, 0, &[0, 1], 25.0, 0.0);
        rows.extend(sung(&library, 1, &[0, 1], 25.0, 50.0));
        let turns = run(&mut Decider::new(library, Settings::default(), vec![0, 1]), all_but_the_end(&rows));
        // Until it is heard, the last song is expected to go on.
        let next: Vec<_> = turns.iter().filter(|t| t.0 > 58.0 || t.1 == 1).map(|t| (t.1, t.2)).collect();
        assert_eq!(next, [(1, 0), (1, 1)]);
    }

    #[test]
    fn words_that_are_spoken_change_nothing_even_a_whole_verse() {
        let library = library();
        let mut rows = sung(&library, 0, &[0, 1], 25.0, 0.0);
        rows.iter_mut().for_each(|r| r.sing = false);
        assert_eq!(run(&mut Decider::new(library, Settings::default(), vec![]), &rows), []);
    }

    #[test]
    fn nothing_is_chosen_from_noise_and_silence() {
        let library = library();
        let rows: Vec<Row> = (1..90)
            .map(|t| Row { t: t as f64, text: ["", "you", "Thank you.", "la la la la la"][t % 4].into(), rms: 0.02, ns: None, sing: true })
            .collect();
        let mut d = Decider::new(library, Settings::default(), vec![]);
        for r in &rows {
            assert_eq!(d.step(r), Step::default());
        }
    }

    #[test]
    fn a_song_with_no_words_on_a_slide_does_not_upset_it() {
        let mut all = songs();
        all[0].verses.push(("Interlude".into(), "\n…\n".into()));
        all.push(SongText { title: "Instrumental".into(), verses: vec![("Chorus".into(), String::new())] });
        let library = Arc::new(Library::new(all));
        let rows = sung(&library, 0, &[0, 1, 2], 25.0, 0.0);
        let last = library.songs.len() - 1;
        let turns = run(&mut Decider::new(library, Settings::default(), vec![last]), all_but_the_end(&rows));
        assert_eq!(turns.iter().map(|t| (t.1, t.2)).collect::<Vec<_>>(), [(0, 0), (0, 1), (0, 2)]);
    }
}
