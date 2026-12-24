// The listening engine, put together: once a second the last few seconds of
// sound become rough text (listener.rs), the sound says whether people are
// singing (sing.rs), and the two decide which slide should be up (decide.rs).

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::decide::{words, Decider, Library, Row, Settings, SongText};
use super::listener::{runs_here, Listen, Whisper, WINDOW};
use super::microphone::{SystemMicrophones, RATE};
use super::sing::{Sing, SingSettings};
use super::{Decision, Engine, Installed};

// Looked for in the folder the library is in. Without at least one of them
// there is no Follow. See "Follow" in the README for where they come from.
const FOLDER: &str = "models";
const MODEL: &str = "follow-base.bin";
const SMALL_MODEL: &str = "follow-tiny.bin";

const TOO_OLD: &str = "This computer's processor is too old to follow the singing (it lacks AVX and F16C). \
    Everything else in HymnBeam works as usual.";

// `data`: the folder the library is in. An error is for the operator to read:
// the model is there, but this computer cannot run it.
pub fn installed(data: &Path) -> Result<Option<Installed>, String> {
    installed_on(data, runs_here())
}

fn installed_on(data: &Path, runs_here: bool) -> Result<Option<Installed>, String> {
    let models: Vec<PathBuf> =
        [MODEL, SMALL_MODEL].iter().map(|m| data.join(FOLDER).join(m)).filter(|m| m.is_file()).collect();
    if models.is_empty() {
        return Ok(None);
    }
    if !runs_here {
        return Err(TOO_OLD.into());
    }
    Ok(Some(Installed {
        name: "Whisper".into(),
        microphones: Box::new(SystemMicrophones),
        engine: Box::new(move |collection| Ok(Box::new(make(&models, collection)?))),
    }))
}

// The models are tried in the order given, the later ones if this computer is
// too slow for the earlier.
pub fn make(models: &[PathBuf], collection: Option<i64>) -> Result<Ears, String> {
    let (library, ids, plan) = songs(collection)?;
    let (first, rest) = models.split_first().ok_or("There is no listening model")?;
    let listener = Box::new(Whisper::open(first)?);
    let mut rest: VecDeque<PathBuf> = rest.iter().cloned().collect();
    let smaller = Box::new(move || rest.pop_front().and_then(|m| Whisper::open(&m).ok()).map(|w| Box::new(w) as _));
    Ok(Ears::new(listener, smaller, library, ids, plan))
}

// ---- The library ------------------------------------------------------------

// Every song there is, their ids by their place in it, and the places of the
// songs in the open collection.
fn songs(collection: Option<i64>) -> Result<(Arc<Library>, Vec<i64>, Vec<usize>), String> {
    let (mut ids, mut texts) = (vec![], vec![]);
    for song in crate::export::get_all_songs_with_verses()? {
        if !song.verses.is_empty() {
            ids.push(song.id);
            texts.push(SongText { title: song.title, verses: song.verses });
        }
    }
    if ids.is_empty() {
        return Err("There are no songs in the library to follow".into());
    }
    let mut plan = vec![];
    // Without its order of service it can still follow.
    let planned = collection.and_then(|id| crate::collections::get_collection(id).ok().flatten());
    for id in planned.iter().flat_map(|c| &c.songs).filter_map(|entry| entry.song_id) {
        if let Some(i) = ids.iter().position(|&x| x == id).filter(|i| !plan.contains(i)) {
            plan.push(i);
        }
    }
    Ok((Arc::new(Library::new(texts)), ids, plan))
}

// ---- Is anyone singing? -----------------------------------------------------

// sing.py's detector with what the text adds: how fast different words come.
// (gate() in research/follow/drive.py.)
pub struct Gate {
    sing: Sing,
    recent: VecDeque<(f64, HashSet<String>)>,
}

impl Gate {
    pub fn new(s: SingSettings) -> Self {
        Gate { sing: Sing::new(s), recent: VecDeque::new() }
    }

    // `sound`: what came since the last time. `t` and `text`: as in a `Row`.
    pub fn hear(&mut self, t: f64, text: &str, sound: &[f32]) -> bool {
        while self.recent.front().is_some_and(|(then, _)| *then < t - 5.5) {
            self.recent.pop_front();
        }
        let new: HashSet<String> = words(text).into_iter().collect();
        let old = self.recent.front().filter(|(then, _)| t - then >= 4.5);
        let count = new.len() + old.map_or(0, |(_, old)| old.difference(&new).count());
        self.recent.push_back((t, new));
        // Once they sing, how many words there are says nothing.
        self.sing.push(sound, (!self.sing.state).then_some(count as f64 / 10.0));
        self.sing.state
    }
}

// ---- Keeping up -------------------------------------------------------------

// A pass must be done well within the second until the next.
const SLOW: Duration = Duration::from_millis(800);
const PASSES: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Effort {
    TwoThreads,
    // Two may be slower than one where there is hardly more than one to have.
    OneThread,
    // Whichever number of threads did better, and a smaller model.
    Smaller(i32),
}

struct Pace {
    effort: Effort,
    took: Vec<Duration>,
    // How long a pass took with two threads.
    two: Duration,
}

impl Pace {
    fn new() -> Self {
        Pace { effort: Effort::TwoThreads, took: vec![], two: Duration::ZERO }
    }

    fn threads(&self) -> i32 {
        match self.effort {
            Effort::TwoThreads => 2,
            Effort::OneThread => 1,
            Effort::Smaller(threads) => threads,
        }
    }

    // One pass more. True: a smaller model is needed. The middle one of the
    // last few counts, so that one hiccup changes nothing.
    fn took(&mut self, pass: Duration) -> bool {
        self.took.push(pass);
        if self.took.len() < PASSES {
            return false;
        }
        self.took.sort_unstable();
        let usual = self.took[PASSES / 2];
        self.took.clear();
        if usual <= SLOW {
            return false;
        }
        match self.effort {
            Effort::TwoThreads => {
                self.two = usual;
                self.effort = Effort::OneThread;
                false
            }
            Effort::OneThread => {
                self.effort = Effort::Smaller(if usual < self.two { 1 } else { 2 });
                true
            }
            Effort::Smaller(_) => false,
        }
    }
}

// ---- The engine -------------------------------------------------------------

type Smaller = Box<dyn FnMut() -> Option<Box<dyn Listen>> + Send>;

pub struct Ears {
    listener: Box<dyn Listen>,
    smaller: Smaller,
    pace: Pace,
    gate: Gate,
    decider: Decider,
    ids: Vec<i64>,
    // The last few seconds, and what came since the last pass.
    window: VecDeque<f32>,
    fresh: Vec<f32>,
    samples: u64,
    up: Option<(i64, usize, f32)>,
}

impl Ears {
    fn new(listener: Box<dyn Listen>, smaller: Smaller, library: Arc<Library>, ids: Vec<i64>, plan: Vec<usize>) -> Self {
        let settings = Settings::default();
        Ears {
            listener,
            smaller,
            pace: Pace::new(),
            gate: Gate::new(settings.sing.clone()),
            decider: Decider::new(library, settings, plan),
            ids,
            window: VecDeque::new(),
            fresh: vec![],
            samples: 0,
            up: None,
        }
    }
}

impl Engine for Ears {
    fn hear(&mut self, audio: &[f32], behind: bool) -> Result<Option<Decision>, String> {
        self.samples += audio.len() as u64;
        self.fresh.extend_from_slice(audio);
        self.window.extend(audio);
        let extra = self.window.len().saturating_sub(WINDOW * RATE);
        self.window.drain(..extra);
        // About once a second, and only on the newest sound.
        if self.fresh.len() < RATE || behind {
            return Ok(None);
        }
        let sound: Vec<f32> = self.window.iter().copied().collect();
        let began = Instant::now();
        let text = self.listener.hear(&sound, self.pace.threads())?;
        if self.pace.took(began.elapsed()) {
            if let Some(smaller) = (self.smaller)() {
                self.listener = smaller;
            }
        }
        let t = self.samples as f64 / RATE as f64;
        let rms = (sound.iter().map(|&x| x as f64 * x as f64).sum::<f64>() / sound.len() as f64).sqrt();
        let sing = self.gate.hear(t, &text, &std::mem::take(&mut self.fresh));
        // How sure whisper.cpp is that there is no voice is not on the scale
        // the bench was tuned with, so it is left out.
        let step = self.decider.step(&Row { t, text: text.clone(), rms, ns: None, sing });
        if let Some(slide) = step.turned {
            self.up = Some((self.ids[slide.song], slide.verse, slide.p as f32));
        }
        let up = self.up.filter(|_| step.sure);
        Ok(Some(Decision {
            song_id: up.map(|u| u.0),
            verse_index: up.map(|u| u.1),
            confidence: up.map_or(0.0, |u| u.2),
            heard: text,
        }))
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
