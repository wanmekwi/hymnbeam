// Follow: the slides keep up with the singing.
//
// An engine listens to the room and says which song is being sung and where in
// it. As with the remote control, nothing here changes what is on screen: a
// decision is passed to the operator window as a `follow-decision` event and
// carried out there by the functions the keyboard uses (frontend/js/follow.js),
// which also decides when to hold still and when the operator has taken over.
//
// The engine is only in builds with the cargo feature `follow`, which is off by
// default and in releases. Without it, or without its model file, `installed()`
// below returns None, `follow_state` says so, `follow_start` refuses, and the
// operator window shows no sign of Follow at all; without the feature no audio
// library is even linked. The engine:
//   follow/microphone.rs   microphones, brought to 16 kHz mono (cpal)
//   follow/listener.rs     sound to rough text (whisper.cpp)
//   follow/sing.rs         are people singing?
//   follow/decide.rs       which song, and which slide of it
//   follow/verses.rs       which Bible verse is announced or read, while nobody sings
//   follow/engine.rs       those put together, and keeping up on slow computers
//
// Song ids and verse numbers are the library's (songs.rs): the engine reads the
// songs when it is made, which is each time Follow is turned on. The operator
// window turns Follow off when the library is replaced.
//
// The promises made to the operator in Settings are kept here, and an engine
// must keep them too:
//   - sound stays in this computer, in memory, and only until the engine has
//     heard it. It is never written to disk, logged or sent anywhere;
//   - once `stop` returns, the microphone is closed and no decision follows.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};

use once_cell::sync::Lazy;
use serde::Serialize;

#[cfg(feature = "follow")]
mod decide;
#[cfg(feature = "follow")]
mod engine;
#[cfg(feature = "follow")]
mod listener;
#[cfg(feature = "follow")]
mod microphone;
#[cfg(feature = "follow")]
mod sing;
#[cfg(feature = "follow")]
mod verses;

const NO_ENGINE: &str = "No listening engine is installed";
const OVERTAKEN: &str = "Follow was turned off before it had started";
const ENGINE_FAILED: &str = "The listening engine failed";
const MICROPHONE_CLOSED: &str = "The microphone stopped";
const NOT_CONNECTED: &str = "That microphone is not connected. Choose another in Settings";
// Pieces of sound, each about a tenth of a second, that may wait while the
// engine is busy. It catches up on all of them at once, so there are only ever
// this many if it hangs; then the newest are dropped.
const WAITING: usize = 300;

// Since it was turned on nothing but digital silence has come for this long: a
// microphone that is muted or, on macOS, one HymnBeam may not listen to.
const SILENT_SECONDS: usize = 15;
// What still counts as digital silence: samples that differ by less than this.
// The quietest room is not that still. A microphone's own noise is some ten
// times as much or more, even at 24 bits.
const STILL: f32 = 1e-5;
const RATE: usize = 16_000;

// ---- What an engine is ------------------------------------------------------

// Where the singing, or the reading, is. It stands until the next one, so an
// engine that is no longer sure must say so, by naming neither.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Decision {
    pub song_id: Option<i64>,
    // The verse's place among the song's verses, from 0, as the library has them.
    pub verse_index: Option<usize>,
    // The Bible verse that was announced or is being read. Never with a song.
    pub bible: Option<Scripture>,
    // 0 to 1, for the record: what is not sure enough to act on is not named.
    pub confidence: f32,
    // The last words heard, for the operator to see. Shown, never kept.
    pub heard: String,
}

// As bible.rs has them: the book by its code, such as 43N.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Scripture {
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Microphone {
    pub id: String,
    pub name: String,
}

// Without an engine, only the tests make these.
#[cfg_attr(not(feature = "follow"), allow(dead_code))]
pub enum Heard {
    // Mono, 16,000 samples a second, each from -1 to 1.
    Audio(Vec<f32>),
    // The microphone is gone (unplugged, or taken by the system), and why.
    Lost(String),
}

pub trait Microphones: Send + Sync {
    fn list(&self) -> Vec<Microphone>;
    // Opens one (None: the system's own choice) and passes on what it hears
    // until what is returned is dropped, which must close it. A sound library
    // whose stream may not leave its thread keeps it on one of its own.
    fn open(&self, id: Option<&str>, hear: Box<dyn Fn(Heard) + Send>) -> Result<Box<dyn Send>, String>;
}

pub trait Engine: Send {
    // Called with each piece of sound, in order, on a thread of its own, so it
    // may take its time. `behind`: more has come in meanwhile, so it had better
    // take this in and think only when it has the rest. None: nothing new to
    // say. An error ends the listening, and the operator is told.
    fn hear(&mut self, audio: &[f32], behind: bool) -> Result<Option<Decision>, String>;
}

// Given the open collection, if there is one: the songs to expect.
pub type MakeEngine = Box<dyn Fn(Option<i64>) -> Result<Box<dyn Engine>, String> + Send + Sync>;

pub struct Installed {
    pub name: String,
    pub microphones: Box<dyn Microphones>,
    // Makes one ready to listen, afresh each time Follow is turned on: what
    // was heard before is not carried over. Loading a model belongs here.
    pub engine: MakeEngine,
}

// The engine there is, looked for once, when it is first asked after. An error
// is for the operator to read: there is one, but this computer cannot run it.
#[cfg(feature = "follow")]
fn installed() -> Result<Option<Installed>, String> {
    let library = crate::db::get_db_path();
    engine::installed(library.parent().unwrap_or(&library))
}

#[cfg(not(feature = "follow"))]
fn installed() -> Result<Option<Installed>, String> {
    Ok(None)
}

// ---- On and off -------------------------------------------------------------

#[derive(Debug, PartialEq)]
pub enum Told {
    Decision(Decision),
    // It stopped by itself, and why.
    Stopped(String),
    // Nothing at all comes from the microphone (false), or now it does (true).
    // It goes on listening either way.
    Sound(bool),
}

// Called with what there is to tell the operator window. In the app this emits
// an event; tests collect them instead. It must not call `stop` itself.
pub type Tell = Arc<dyn Fn(Told) + Send + Sync>;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct State {
    // The engine's name, or None: there is nothing to turn on.
    pub engine: Option<String>,
    // Why there is none, if there would be on another computer.
    pub unavailable: Option<String>,
    pub listening: bool,
    pub microphones: Vec<Microphone>,
}

pub struct Follow {
    installed: Option<Installed>,
    unavailable: Option<String>,
    inner: Mutex<Inner>,
}

struct Inner {
    // Counts every start and stop, so that a start that was slow (a model to
    // load) can tell that it is no longer wanted.
    asked: u64,
    session: Option<Session>,
}

struct Session {
    run: u64,
    on: Arc<Mutex<bool>>,
    microphone: Box<dyn Send>,
}

impl Session {
    fn close(self) {
        // Held while a decision is passed on, so none can follow this.
        *lock(&self.on) = false;
        drop(self.microphone);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Follow {
    pub fn new(installed: Result<Option<Installed>, String>) -> Self {
        let (installed, unavailable) = match installed {
            Ok(installed) => (installed, None),
            Err(why) => (None, Some(why)),
        };
        Follow { installed, unavailable, inner: Mutex::new(Inner { asked: 0, session: None }) }
    }

    pub fn state(&self) -> State {
        State {
            engine: self.installed.as_ref().map(|i| i.name.clone()),
            unavailable: self.unavailable.clone(),
            listening: lock(&self.inner).session.is_some(),
            microphones: self.installed.as_ref().map(|i| i.microphones.list()).unwrap_or_default(),
        }
    }

    // Ends whatever is running or still starting. The number is the caller's,
    // to see later whether anyone has asked for something else since.
    fn supersede(&self) -> u64 {
        let (run, session) = {
            let mut inner = lock(&self.inner);
            inner.asked += 1;
            (inner.asked, inner.session.take())
        };
        if let Some(session) = session {
            session.close();
        }
        run
    }

    pub fn stop(&self) {
        self.supersede();
    }

    // Takes as long as the engine takes to load. Starting again starts afresh.
    pub fn start(
        self: &Arc<Self>,
        microphone: Option<&str>,
        collection: Option<i64>,
        tell: Tell,
    ) -> Result<(), String> {
        let installed = self.installed.as_ref().ok_or(NO_ENGINE)?;
        let run = self.supersede();
        if let Some(id) = microphone {
            if !installed.microphones.list().iter().any(|m| m.id == id) {
                return Err(NOT_CONNECTED.to_string());
            }
        }
        let engine = (installed.engine)(collection)?;
        if lock(&self.inner).asked != run {
            return Err(OVERTAKEN.to_string());
        }
        let (send, heard) = sync_channel(WAITING);
        let opened = installed.microphones.open(
            microphone,
            Box::new(move |h| {
                let _ = match h {
                    Heard::Audio(_) => send.try_send(h).is_ok(),
                    // Not to be missed, even if the engine is behind.
                    Heard::Lost(_) => send.send(h).is_ok(),
                };
            }),
        )?;
        let on = Arc::new(Mutex::new(true));
        let session = Session { run, on: on.clone(), microphone: opened };
        {
            let mut inner = lock(&self.inner);
            if inner.asked != run {
                drop(inner);
                session.close();
                return Err(OVERTAKEN.to_string());
            }
            inner.session = Some(session);
        }
        let follow = self.clone();
        std::thread::spawn(move || {
            let why = catch_unwind(AssertUnwindSafe(|| listen(&on, heard, engine, &tell)))
                .unwrap_or_else(|_| ENGINE_FAILED.to_string());
            follow.ended(run, why, &tell);
        });
        Ok(())
    }

    // The listening thread is done. If it was not told to be, the operator
    // must not go on being shown that it is listening.
    fn ended(&self, run: u64, why: String, tell: &Tell) {
        let session = {
            let mut inner = lock(&self.inner);
            if inner.session.as_ref().is_some_and(|s| s.run == run) { inner.session.take() } else { None }
        };
        if let Some(session) = session {
            session.close();
            tell(Told::Stopped(why));
        }
    }
}

// Whether the microphone gives any sound at all. Only until the first of it:
// after that the microphone works, and one that shuts itself off when nobody
// speaks, as some do, may be as silent in a prayer as it likes.
#[derive(Default)]
struct Silence {
    broken: bool,
    told: bool,
    samples: usize,
}

impl Silence {
    // What to tell the operator, if anything.
    fn hear(&mut self, audio: &[f32]) -> Option<Told> {
        if self.broken {
            return None;
        }
        let (low, high) = audio.iter().fold((f32::MAX, f32::MIN), |(l, h), &x| (l.min(x), h.max(x)));
        if high - low > STILL {
            self.broken = true;
            return self.told.then_some(Told::Sound(true));
        }
        self.samples += audio.len();
        if self.told || self.samples < SILENT_SECONDS * RATE {
            return None;
        }
        self.told = true;
        Some(Told::Sound(false))
    }
}

// Sound in, decisions out, until it is turned off or the sound ends: then why.
fn listen(on: &Mutex<bool>, heard: Receiver<Heard>, mut engine: Box<dyn Engine>, tell: &Tell) -> String {
    let mut silence = Silence::default();
    let mut next = heard.recv().ok();
    while let Some(h) = next {
        // Turned off: what was still waiting to be heard is dropped unheard.
        if !*lock(on) {
            break;
        }
        match h {
            Heard::Lost(why) => return why,
            Heard::Audio(audio) => {
                if let Some(told) = silence.hear(&audio) {
                    let on = lock(on);
                    if !*on {
                        break;
                    }
                    tell(told);
                }
                let waiting = heard.try_recv().ok();
                let decision = match engine.hear(&audio, matches!(waiting, Some(Heard::Audio(_)))) {
                    Ok(decision) => decision,
                    Err(why) => return format!("{ENGINE_FAILED}: {why}"),
                };
                if let Some(decision) = decision {
                    let on = lock(on);
                    if !*on {
                        break;
                    }
                    tell(Told::Decision(decision));
                }
                next = waiting.or_else(|| heard.recv().ok());
            }
        }
    }
    MICROPHONE_CLOSED.to_string()
}

static FOLLOW: Lazy<Arc<Follow>> = Lazy::new(|| Arc::new(Follow::new(installed())));

// ---- Commands for the operator window ---------------------------------------

fn tell_operator<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Tell {
    use tauri::{Emitter, Manager};
    Arc::new(move |told| {
        let Some(operator) = app.get_webview_window("operator") else { return };
        let _ = match told {
            Told::Decision(decision) => operator.emit("follow-decision", decision),
            Told::Stopped(reason) => operator.emit("follow-stopped", serde_json::json!({ "reason": reason })),
            Told::Sound(sound) => operator.emit("follow-sound", serde_json::json!({ "sound": sound })),
        };
    })
}

// On a thread of its own: an engine may take seconds to load, and neither
// window may freeze meanwhile.
#[tauri::command]
pub async fn follow_start(
    app: tauri::AppHandle,
    microphone: Option<String>,
    collection: Option<i64>,
) -> Result<State, String> {
    let tell = tell_operator(app);
    tauri::async_runtime::spawn_blocking(move || {
        FOLLOW.start(microphone.as_deref(), collection, tell)?;
        Ok(FOLLOW.state())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn follow_stop() {
    FOLLOW.stop();
}

#[tauri::command(async)]
pub fn follow_state() -> State {
    FOLLOW.state()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc::{channel, Sender};
    use std::time::{Duration, Instant};

    type Hear = Box<dyn Fn(Heard) + Send>;

    // A room to listen to: the test speaks into whichever microphone is open.
    #[derive(Clone, Default)]
    struct Room {
        hear: Arc<Mutex<Option<Hear>>>,
        opened: Arc<Mutex<Vec<Option<String>>>>,
        closed: Arc<AtomicUsize>,
    }

    struct Open(Arc<AtomicUsize>);
    impl Drop for Open {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    impl Microphones for Room {
        fn list(&self) -> Vec<Microphone> {
            vec![Microphone { id: "desk".into(), name: "Sound desk".into() }]
        }
        fn open(&self, id: Option<&str>, hear: Hear) -> Result<Box<dyn Send>, String> {
            lock(&self.opened).push(id.map(str::to_string));
            *lock(&self.hear) = Some(hear);
            Ok(Box::new(Open(self.closed.clone())))
        }
    }

    impl Room {
        // The sample is the verse the stand-in engine will name.
        fn sing(&self, verse: usize) {
            lock(&self.hear).as_ref().unwrap()(Heard::Audio(vec![verse as f32]));
        }
        fn opened(&self) -> usize {
            lock(&self.opened).len()
        }
        fn closed(&self) -> usize {
            self.closed.load(Ordering::SeqCst)
        }
    }

    fn decision(verse: usize) -> Decision {
        Decision { song_id: Some(7), verse_index: Some(verse), bible: None, confidence: 0.9, heard: "words".into() }
    }

    const BREAKS: usize = 99;
    const GIVES_UP: usize = 98;
    struct Parrot;
    impl Engine for Parrot {
        fn hear(&mut self, audio: &[f32], _: bool) -> Result<Option<Decision>, String> {
            let verse = audio[0] as usize;
            assert_ne!(verse, BREAKS, "the engine breaks");
            if verse == GIVES_UP {
                return Err("it gives up".into());
            }
            Ok(Some(decision(verse)))
        }
    }

    fn follow_with(room: &Room, engine: MakeEngine) -> Arc<Follow> {
        Arc::new(Follow::new(Ok(Some(Installed {
            name: "Parrot".into(),
            microphones: Box::new(room.clone()),
            engine,
        }))))
    }

    fn parrot(room: &Room) -> Arc<Follow> {
        follow_with(room, Box::new(|_| Ok(Box::new(Parrot))))
    }

    fn collector() -> (Tell, Receiver<Told>) {
        let (send, told) = channel();
        let send = Mutex::new(send);
        (Arc::new(move |t| { let _ = lock(&send).send(t); }), told)
    }

    fn next(told: &Receiver<Told>) -> Told {
        told.recv_timeout(Duration::from_secs(5)).expect("something to be told")
    }

    fn nothing_more(told: &Receiver<Told>) {
        assert!(told.recv_timeout(Duration::from_millis(100)).is_err());
    }

    #[cfg(not(feature = "follow"))]
    #[test]
    fn what_ships_has_no_engine_says_so_and_will_not_start() {
        let follow = Arc::new(Follow::new(installed()));
        let nothing = State { engine: None, unavailable: None, listening: false, microphones: vec![] };
        assert_eq!(follow.state(), nothing);
        let (tell, told) = collector();
        assert_eq!(follow.start(None, None, tell), Err(NO_ENGINE.to_string()));
        assert_eq!(follow.state(), nothing);
        assert!(told.try_recv().is_err());
        follow.stop();
    }

    // follow.js reads these names.
    #[test]
    fn a_decision_is_told_in_the_words_the_operator_window_reads() {
        let mut sure = decision(2);
        sure.confidence = 0.5;
        assert_eq!(
            serde_json::to_value(sure).unwrap(),
            serde_json::json!({ "song_id": 7, "verse_index": 2, "bible": null, "confidence": 0.5, "heard": "words" })
        );
        let read = Scripture { book: "43N".into(), chapter: 3, verse: 16 };
        let read = Decision { song_id: None, verse_index: None, bible: Some(read), confidence: 1.0, heard: "for".into() };
        assert_eq!(
            serde_json::to_value(read).unwrap()["bible"],
            serde_json::json!({ "book": "43N", "chapter": 3, "verse": 16 })
        );
    }

    #[test]
    fn nothing_is_opened_until_it_is_started_and_then_decisions_come() {
        let room = Room::default();
        let follow = parrot(&room);
        assert_eq!(follow.state().engine.as_deref(), Some("Parrot"));
        assert!(!follow.state().listening);
        assert_eq!(room.opened(), 0);

        let (tell, told) = collector();
        follow.start(Some("desk"), None, tell).unwrap();
        assert!(follow.state().listening);
        assert_eq!(*lock(&room.opened), vec![Some("desk".to_string())]);
        room.sing(0);
        room.sing(1);
        assert_eq!(next(&told), Told::Decision(decision(0)));
        assert_eq!(next(&told), Told::Decision(decision(1)));
        follow.stop();
    }

    #[test]
    fn stop_closes_the_microphone_and_no_decision_follows() {
        let room = Room::default();
        let follow = parrot(&room);
        let (tell, told) = collector();
        follow.start(None, None, tell).unwrap();
        room.sing(0);
        next(&told);
        follow.stop();
        assert_eq!(room.closed(), 1, "closed by the time stop returns");
        assert!(!follow.state().listening);
        // Even from a microphone that goes on talking after it was closed.
        room.sing(1);
        nothing_more(&told);
        follow.stop();
        assert_eq!(room.closed(), 1);
    }

    // So that a slow one can catch up in one go. And it is told the open
    // collection.
    #[test]
    fn the_engine_is_told_when_more_sound_is_already_waiting() {
        struct Notes(Sender<(usize, bool)>, Arc<Mutex<()>>);
        impl Engine for Notes {
            fn hear(&mut self, audio: &[f32], behind: bool) -> Result<Option<Decision>, String> {
                let _ = self.0.send((audio[0] as usize, behind));
                drop(lock(&self.1));
                Ok(None)
            }
        }
        let room = Room::default();
        let (send, noted) = channel();
        let send = Mutex::new(send);
        let busy = Arc::new(Mutex::new(()));
        let its_busy = busy.clone();
        let follow = follow_with(
            &room,
            Box::new(move |collection| {
                assert_eq!(collection, Some(5));
                Ok(Box::new(Notes(lock(&send).clone(), its_busy.clone())))
            }),
        );
        let held = lock(&busy);
        follow.start(None, Some(5), collector().0).unwrap();
        room.sing(0);
        let note = || noted.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(note(), (0, false));
        (1..4).for_each(|i| room.sing(i));
        drop(held);
        assert_eq!([note(), note(), note()], [(1, true), (2, true), (3, false)]);
        follow.stop();
    }

    // Pieces of a tenth of a second, as a microphone brings them.
    fn silence_after(seconds: usize, sound: impl Fn(usize) -> f32) -> (Silence, Vec<Told>) {
        let mut silence = Silence::default();
        let x: Vec<f32> = (0..seconds * RATE).map(sound).collect();
        let told = x.chunks(RATE / 10).filter_map(|x| silence.hear(x)).collect();
        (silence, told)
    }

    #[test]
    fn a_microphone_that_gives_nothing_at_all_is_reported_once_and_again_when_it_does() {
        let (mut silence, told) = silence_after(60, |_| 0.0);
        assert_eq!(told, [Told::Sound(false)]);
        assert_eq!(silence.hear(&[0.0, 0.001]), Some(Told::Sound(true)));
        assert_eq!(silence.hear(&[0.0, 0.001]), None);
        assert_eq!(silence_after(SILENT_SECONDS - 1, |_| 0.0).1, []);
        // Stuck at one value, or with the last bit of 24 flickering.
        assert_eq!(silence_after(20, |_| 0.02).1, [Told::Sound(false)]);
        assert_eq!(silence_after(20, |i| (i % 2) as f32 / (1 << 23) as f32).1, [Told::Sound(false)]);
    }

    #[test]
    fn a_quiet_prayer_is_not_a_silent_microphone() {
        // A very quiet room through a good microphone: noise around -90 dB.
        let noise = |i: usize| ((i as u32).wrapping_mul(2_654_435_761) >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
        assert_eq!(silence_after(60, |i| noise(i) * 1e-4).1, []);
        // At 16 bits, where that is a flicker of the last bit now and then.
        assert_eq!(silence_after(60, |i| if noise(i) > 0.49 { 1.0 / 32768.0 } else { 0.0 }).1, []);
        // One that shuts itself off when nobody speaks, once it has been heard.
        assert_eq!(silence_after(120, |i| if i < RATE { noise(i) * 0.1 } else { 0.0 }).1, []);
    }

    #[test]
    fn a_silent_microphone_is_told_to_the_operator_and_listening_goes_on() {
        let room = Room::default();
        let follow = parrot(&room);
        let (tell, told) = collector();
        follow.start(None, None, tell).unwrap();
        let bring = |x: Vec<f32>| lock(&room.hear).as_ref().unwrap()(Heard::Audio(x));
        bring(vec![0.0; SILENT_SECONDS * RATE]);
        assert_eq!(next(&told), Told::Sound(false));
        assert_eq!(next(&told), Told::Decision(decision(0)));
        assert!(follow.state().listening);
        bring(vec![1.0, 0.5]);
        assert_eq!(next(&told), Told::Sound(true));
        assert_eq!(next(&told), Told::Decision(decision(1)));
        follow.stop();
    }

    // The engine is in the middle of a piece of sound when it is turned off.
    #[test]
    fn what_the_engine_was_still_working_out_is_not_told() {
        struct Slow(Sender<()>, Arc<AtomicBool>);
        impl Engine for Slow {
            fn hear(&mut self, _: &[f32], _: bool) -> Result<Option<Decision>, String> {
                let _ = self.0.send(());
                while !self.1.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Ok(Some(decision(0)))
            }
        }
        let room = Room::default();
        let (send, working) = channel();
        let send = Mutex::new(send);
        let finish = Arc::new(AtomicBool::new(false));
        let its_finish = finish.clone();
        let follow = follow_with(
            &room,
            Box::new(move |_| Ok(Box::new(Slow(lock(&send).clone(), its_finish.clone())))),
        );
        let (tell, told) = collector();
        follow.start(None, None, tell).unwrap();
        room.sing(0);
        working.recv_timeout(Duration::from_secs(5)).unwrap();
        let asked = Instant::now();
        follow.stop();
        assert!(asked.elapsed() < Duration::from_secs(2), "stop does not wait for the engine");
        finish.store(true, Ordering::SeqCst);
        nothing_more(&told);
    }

    #[test]
    fn turned_off_while_the_engine_loads_the_microphone_is_never_opened() {
        let room = Room::default();
        let (send, loading) = channel();
        let (go, wait) = channel::<()>();
        let (send, wait) = (Mutex::new(send), Mutex::new(wait));
        let follow = follow_with(
            &room,
            Box::new(move |_| {
                let _ = lock(&send).send(());
                let _ = lock(&wait).recv();
                Ok(Box::new(Parrot))
            }),
        );
        let starting = follow.clone();
        let start = std::thread::spawn(move || starting.start(None, None, collector().0));
        loading.recv_timeout(Duration::from_secs(5)).unwrap();
        follow.stop();
        go.send(()).unwrap();
        assert_eq!(start.join().unwrap(), Err(OVERTAKEN.to_string()));
        assert_eq!(room.opened(), 0);
        assert!(!follow.state().listening);
    }

    #[test]
    fn if_the_microphone_or_the_engine_fails_the_operator_is_told() {
        let room = Room::default();
        let follow = parrot(&room);
        let (tell, told) = collector();
        follow.start(None, None, tell.clone()).unwrap();
        lock(&room.hear).as_ref().unwrap()(Heard::Lost("It was unplugged".into()));
        assert_eq!(next(&told), Told::Stopped("It was unplugged".into()));
        assert!(!follow.state().listening);
        assert_eq!(room.closed(), 1);

        follow.start(None, None, tell.clone()).unwrap();
        room.sing(BREAKS);
        assert_eq!(next(&told), Told::Stopped(ENGINE_FAILED.into()));
        assert!(!follow.state().listening);
        assert_eq!(room.closed(), 2);

        follow.start(None, None, tell).unwrap();
        room.sing(GIVES_UP);
        assert_eq!(next(&told), Told::Stopped(format!("{ENGINE_FAILED}: it gives up")));
        assert_eq!(room.closed(), 3);
    }

    #[test]
    fn a_microphone_that_is_not_there_is_refused_and_starting_again_starts_afresh() {
        let room = Room::default();
        let follow = parrot(&room);
        let (tell, told) = collector();
        assert_eq!(follow.start(Some("gone"), None, tell.clone()), Err(NOT_CONNECTED.to_string()));
        assert!(!follow.state().listening);
        assert_eq!(room.opened(), 0);

        follow.start(None, None, tell.clone()).unwrap();
        follow.start(Some("desk"), None, tell).unwrap();
        assert_eq!((room.opened(), room.closed()), (2, 1), "never two at once");
        room.sing(3);
        assert_eq!(next(&told), Told::Decision(decision(3)));
        nothing_more(&told);
        follow.stop();
    }
}
