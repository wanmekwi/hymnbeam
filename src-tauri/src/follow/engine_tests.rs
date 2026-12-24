use super::super::decide::tests as made_up;
use super::super::{Follow, Heard, Microphone, Microphones};
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;

// ---- Which model, and whether at all ----------------------------------------

fn folder(name: &str, models: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hymnbeam-follow-{}-{name}", std::process::id()));
    std::fs::create_dir_all(dir.join(FOLDER)).unwrap();
    for m in models {
        std::fs::write(dir.join(FOLDER).join(m), "not a model").unwrap();
    }
    dir
}

#[test]
fn without_a_model_there_is_no_follow_and_an_old_computer_is_told_why() {
    let (none, some) = (folder("none", &[]), folder("some", &[SMALL_MODEL]));
    assert!(installed_on(&none, true).unwrap().is_none());
    assert!(installed_on(&none, false).unwrap().is_none(), "nothing to explain");
    assert!(installed_on(&none.join("no-such-folder"), true).unwrap().is_none());
    assert_eq!(installed_on(&some, true).unwrap().unwrap().name, "Whisper");
    let old = Follow::new(installed_on(&some, false)).state();
    assert_eq!((old.engine, old.unavailable.as_deref()), (None, Some(TOO_OLD)));
    let _ = (std::fs::remove_dir_all(none), std::fs::remove_dir_all(some));
}

#[test]
fn a_model_that_cannot_be_read_is_an_error_not_a_crash() {
    let _db = crate::db::test_util::setup_temp_db();
    add_songs();
    let dir = folder("broken", &[MODEL]);
    let error = make(&[dir.join(FOLDER).join(MODEL)], None).err().unwrap();
    assert!(error.contains("could not be read"), "{error}");
    let _ = std::fs::remove_dir_all(dir);
}

// ---- The library ------------------------------------------------------------

fn add(title: &str, verses: &[(String, String)]) -> i64 {
    let conn = crate::db::get_connection().unwrap();
    conn.execute("INSERT INTO songs (title) VALUES (?1)", [title]).unwrap();
    let id = conn.last_insert_rowid();
    for (i, (label, text)) in verses.iter().enumerate() {
        conn.execute(
            "INSERT INTO verses (song_id, label, text, position) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![id, label, text, i as i64],
        )
        .unwrap();
    }
    id
}

fn add_songs() -> Vec<i64> {
    made_up::songs().iter().map(|s| add(&s.title, &s.verses)).collect()
}

#[test]
fn the_songs_come_from_the_library_and_the_plan_from_the_open_collection() {
    let _db = crate::db::test_util::setup_temp_db();
    assert!(songs(None).err().unwrap().contains("no songs"));
    add("A title and no verses", &[]);
    let added = add_songs();
    let collection = {
        let conn = crate::db::get_connection().unwrap();
        conn.execute("INSERT INTO setlists (name) VALUES ('Sunday')", []).unwrap();
        conn.last_insert_rowid()
    };
    for id in [added[1], added[0], added[1]] {
        crate::collections::add_item_to_collection(collection, "song", Some(id), None).unwrap();
    }
    let (library, ids, plan) = songs(Some(collection)).unwrap();
    assert_eq!(library.songs.len(), added.len());
    assert_eq!(ids.len(), added.len());
    let place = |id: i64| ids.iter().position(|&x| x == id).unwrap();
    assert_eq!(library.songs[place(added[1])].title, "Seven sparrows");
    assert_eq!(library.songs[place(added[1])].verses[1].0, "Verse 2");
    assert_eq!(plan, [place(added[1]), place(added[0])]);
    assert_eq!(songs(Some(collection + 99)).unwrap().2, Vec::<usize>::new());
}

// ---- Keeping up -------------------------------------------------------------

#[test]
fn a_slow_computer_gets_one_thread_then_the_smaller_model() {
    let pass = |pace: &mut Pace, ms: u64| (0..PASSES).any(|_| pace.took(Duration::from_millis(ms)));
    let mut pace = Pace::new();
    assert!(!pass(&mut pace, 400));
    // Two hiccups are nothing.
    for ms in [400, 3_000, 400, 3_000, 400] {
        assert!(!pace.took(Duration::from_millis(ms)));
    }
    assert_eq!((pace.effort, pace.threads()), (Effort::TwoThreads, 2));
    assert!(!pass(&mut pace, 1_500));
    assert_eq!((pace.effort, pace.threads()), (Effort::OneThread, 1));
    assert!(!pass(&mut pace, 700), "good enough: it stays");
    assert_eq!(pace.effort, Effort::OneThread);
    assert!(pass(&mut pace, 1_800));
    assert_eq!(pace.threads(), 2, "which had done better");
    assert!(!pass(&mut pace, 5_000), "there is nothing smaller");
}

// ---- Sound in, decisions out ------------------------------------------------

struct Script(Vec<String>, Arc<AtomicUsize>);
impl Listen for Script {
    fn hear(&mut self, sound: &[f32], _: i32) -> Result<String, String> {
        assert!(sound.len() <= WINDOW * RATE);
        let n = self.1.fetch_add(1, Ordering::SeqCst);
        self.0.get(n).cloned().ok_or("the end of the script".into())
    }
}

fn chord(i: usize) -> f32 {
    let t = i as f32 / RATE as f32;
    [220.0, 277.2, 329.6].iter().map(|f| (std::f32::consts::TAU * f * t).sin() * 0.1).sum()
}

#[test]
fn a_second_of_sound_is_a_pass_and_what_is_sung_is_told_by_the_librarys_ids() {
    let library = made_up::library();
    let text = made_up::sung(&library, 0, &[0, 1], 25.0, 0.0).into_iter().take(46).map(|r| r.text).collect();
    let passes = Arc::new(AtomicUsize::new(0));
    let ids = (0..library.songs.len() as i64).map(|i| 100 + i).collect();
    let mut ears = Ears::new(
        Box::new(Script(text, passes.clone())),
        Box::new(|| None),
        library,
        ids,
        vec![],
        Bible::new(crate::bible::KJV_JSON).unwrap(),
    );
    let mut told = vec![];
    for i in 0..460 {
        let piece: Vec<f32> = (i * 1_600..(i + 1) * 1_600).map(chord).collect();
        // While more is waiting it only takes it in.
        let decision = ears.hear(&piece, i % 10 != 9).unwrap();
        assert_eq!(decision.is_some(), i % 10 == 9);
        told.extend(decision);
    }
    assert_eq!(passes.load(Ordering::SeqCst), 46);
    assert_eq!((told[0].song_id, told[0].verse_index), (None, None), "not sure yet");
    let mut slides: Vec<_> = told.iter().filter_map(|d| Some((d.song_id?, d.verse_index?))).collect();
    slides.dedup();
    assert_eq!(slides, [(100, 0), (100, 1)]);
    assert!(ears.hear(&[0.0; RATE], false).is_err(), "a failing recogniser ends it");
}

#[test]
fn a_verse_is_told_while_nobody_sings_and_the_song_takes_over_again() {
    let library = made_up::library();
    let sung = || made_up::sung(&library, 0, &[0, 1], 25.0, 0.0).into_iter().take(46).map(|r| r.text);
    let read = super::super::verses::tests::windows(
        "John chapter 3 verse 16 for God so loved the world that he gave his only begotten Son",
    );
    // Sung, nobody, read, and the same sung again.
    let silence = vec![String::new(); 20];
    let texts: Vec<(bool, String)> = (sung().map(|x| (true, x)))
        .chain(silence.into_iter().chain(read).map(|x| (false, x)))
        .chain(sung().map(|x| (true, x)))
        .collect();
    let mut ears = Ears::new(
        Box::new(Script(texts.iter().map(|x| x.1.clone()).collect(), Arc::default())),
        Box::new(|| None),
        library.clone(),
        (0..library.songs.len() as i64).collect(),
        vec![],
        Bible::new(crate::bible::KJV_JSON).unwrap(),
    );
    let john = Scripture { book: "43N".into(), chapter: 3, verse: 16 };
    let (mut slides, mut sung_for) = (vec![], 0);
    for (second, (singing, _)) in texts.iter().enumerate() {
        let sound: Vec<f32> =
            (second * RATE..(second + 1) * RATE).map(|i| if *singing { chord(i) } else { 0.0 }).collect();
        let d = ears.hear(&sound, false).unwrap().unwrap();
        assert!(d.song_id.is_none() || d.bible.is_none(), "one or the other");
        // It takes some seconds of sound to tell that they sing.
        sung_for = if *singing { sung_for + 1 } else { 0 };
        assert!(d.bible.is_none() || sung_for < 12, "no verse while they sing");
        assert!(d.bible.iter().all(|b| *b == john));
        if d.bible.is_some() || d.song_id.is_some() {
            slides.push((d.bible.is_some(), d.verse_index));
        }
    }
    slides.dedup();
    let (song, verse) = (|v| (false, Some(v)), (true, None));
    let at = slides.iter().position(|s| *s == verse).expect("the verse");
    // The next slide may still go up as the last words fade.
    assert!(slides[..at].starts_with(&[song(0), song(1)]), "{slides:?}");
    assert!(slides[at + 1..].ends_with(&[song(0), song(1)]), "{slides:?}");
}

// The song's slide that was up stays believed in through a pause. It must not
// push the verse aside for that alone.
#[test]
fn a_loud_reader_taken_for_singing_does_not_bring_the_last_song_back() {
    let library = made_up::library();
    let sung: Vec<String> =
        made_up::sung(&library, 0, &[0], 25.0, 0.0).into_iter().take(21).map(|r| r.text).collect();
    let read = super::super::verses::tests::windows(
        "John chapter 3 verse 16 for God so loved the world that he gave his only begotten Son that whosoever \
         believeth in him should not perish",
    );
    let (songs, seconds) = (sung.len(), sung.len() + read.len());
    let mut ears = Ears::new(
        Box::new(Script(sung.into_iter().chain(read).collect(), Arc::default())),
        Box::new(|| None),
        library.clone(),
        (0..library.songs.len() as i64).collect(),
        vec![],
        Bible::new(crate::bible::KJV_JSON).unwrap(),
    );
    let mut verse = None;
    for second in 0..seconds {
        // After the song nobody sings for a moment; then the detector errs.
        if second == songs {
            ears.gate = Gate::new(SingSettings::default());
        }
        if verse.is_some_and(|at| second > at + 1) {
            ears.gate.sing.state = true;
        }
        let sound = vec![0.0; RATE];
        let sound = if second < songs { (0..RATE).map(chord).collect() } else { sound };
        let d = ears.hear(&sound, false).unwrap().unwrap();
        if d.bible.is_some() {
            verse = verse.or(Some(second));
        }
        assert!(second < songs || d.song_id.is_none() || verse.is_none(), "second {second}: {d:?}");
    }
    assert!(verse.is_some());
}

// ---- Against the bench ------------------------------------------------------
//
// These need recordings and a song library that are never in this repository.
// research/follow/README.md says what is in the folder FOLLOW_DATA names.

fn bench() -> PathBuf {
    std::env::var_os("FOLLOW_DATA").expect("FOLLOW_DATA names the bench's folder").into()
}

fn bench_songs() -> Vec<SongText> {
    let songs: serde_json::Value =
        serde_json::from_slice(&std::fs::read(bench().join("songs.json")).unwrap()).unwrap();
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let verses = |s: &serde_json::Value| {
        s["verses"].as_array().unwrap().iter().map(|v| (text(&v["label"]), text(&v["text"]))).collect()
    };
    songs.as_array().unwrap().iter().map(|s| SongText { title: text(&s["title"]), verses: verses(s) }).collect()
}

// 16 kHz, mono, 16 bit. What comes before the sound varies in length.
fn bench_sound(service: &str) -> Vec<f32> {
    let wav = std::fs::read(bench().join(format!("wav/{service}.wav"))).unwrap();
    let data = wav[..4096].windows(4).position(|w| w == b"data").expect("a WAV file") + 8;
    wav[data..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()
}

// Compares with what tests/follow-parity.py wrote: the rows with the singing gate, and the decisions, with and without the order of service.
//   FOLLOW_DATA=... PARITY=folder cargo test --release --features follow -- --ignored --nocapture parity_with_the_bench
#[test]
#[ignore]
fn parity_with_the_bench() {
    let library = Arc::new(Library::new(bench_songs()));
    let folder = PathBuf::from(std::env::var_os("PARITY").expect("PARITY names the folder follow-parity.py wrote to"));
    for service in ["mar", "aug"] {
        let theirs: serde_json::Value =
            serde_json::from_slice(&std::fs::read(folder.join(format!("{service}.json"))).unwrap()).unwrap();
        let sound = bench_sound(service);
        let (mut gate, mut at) = (Gate::new(SingSettings::default()), 0);
        let (mut rows, mut gates, mut furthest) = (vec![], 0, 0f64);
        let started = Instant::now();
        for r in theirs["rows"].as_array().unwrap() {
            let (t, text) = (r["t"].as_f64().unwrap(), r["text"].as_str().unwrap_or_default());
            let to = (t * RATE as f64) as usize;
            // The bench skips what is not sung; it then warms up again.
            if to - at > 60 * RATE {
                gate = Gate::new(SingSettings::default());
                at = to - 30 * RATE;
            }
            let sing = gate.hear(t, text, &sound[at..to]);
            at = to;
            gates += (sing == r["sing"].as_bool().unwrap()) as usize;
            furthest = furthest.max((gate.sing.p - r["psing"].as_f64().unwrap()).abs());
            rows.push(Row { t, text: text.into(), rms: r["rms"].as_f64().unwrap(), ns: r["ns"].as_f64(), sing });
        }
        println!(
            "{service}: singing or not, same in {gates} of {} rows, probability differs by at most {furthest:.1e}, {:.1?}",
            rows.len(), started.elapsed(),
        );
        for (name, run) in theirs["runs"].as_object().unwrap() {
            let plan = run["plan"].as_array().unwrap().iter().map(|i| i.as_u64().unwrap() as usize).collect();
            let mut decider = Decider::new(library.clone(), Settings::default(), plan);
            let started = Instant::now();
            let ours: Vec<(f64, usize, usize, f64)> = rows
                .iter()
                .filter_map(|r| decider.step(r).turned.map(|s| (r.t + 1.0, s.song, s.verse, s.p)))
                .collect();
            let took = started.elapsed();
            let theirs: Vec<(f64, usize, usize, f64)> =
                serde_json::from_value(run["log"].clone()).unwrap();
            let same = |a: &&(f64, usize, usize, f64)| theirs.iter().any(|b| (a.0, a.1, a.2) == (b.0, b.1, b.2));
            let identical = ours.iter().filter(same).count();
            // Where the same slides come in the same order, how far apart?
            let slides = |log: &[(f64, usize, usize, f64)]| log.iter().map(|x| (x.1, x.2)).collect::<Vec<_>>();
            let in_order = slides(&ours) == slides(&theirs);
            let pairs = || ours.iter().zip(&theirs);
            let late = pairs().map(|(a, b)| (a.0 - b.0).abs()).fold(0.0, f64::max);
            let p = pairs().map(|(a, b)| (a.3 - b.3).abs()).fold(0.0, f64::max);
            println!(
                "{service}, {name}: {identical} of {} decisions identical (we have {}), same slides in order: {in_order}, \
                 largest difference {late:.1} s and {p:.1e} in p; {:.1} ms a row",
                theirs.len(), ours.len(), took.as_secs_f64() * 1e3 / rows.len() as f64,
            );
            assert!(in_order && late <= 1.0);
        }
    }
}

// A recording in place of a microphone: at 48 kHz with two channels, a tenth
// of a second at a time, through the same conversion as a real one. The next
// second comes when the engine is done with the last, however fast that is.
struct Recording {
    sound: Mutex<Option<Vec<f32>>>,
    done: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
}

impl Microphones for Recording {
    fn list(&self) -> Vec<Microphone> {
        vec![]
    }
    fn open(&self, _: Option<&str>, hear: Box<dyn Fn(Heard) + Send>) -> Result<Box<dyn Send>, String> {
        let sound = self.sound.lock().unwrap().take().unwrap();
        let done = self.done.lock().unwrap().take().unwrap();
        std::thread::spawn(move || {
            let mut converter = super::super::microphone::Converter::new(48_000, 2).unwrap();
            for second in sound.chunks(RATE) {
                for piece in second.chunks(RATE / 10) {
                    // Three times each: crude, but what that adds is above 8 kHz.
                    let raw: Vec<f32> = piece.iter().flat_map(|&x| [x; 6]).collect();
                    let sound = converter.push(&raw).unwrap();
                    if !sound.is_empty() {
                        hear(Heard::Audio(sound));
                    }
                }
                if done.recv().is_err() {
                    return;
                }
            }
            hear(Heard::Lost("the recording ended".into()));
        });
        Ok(Box::new(()))
    }
}

// Says when it has thought: once a second. Pretends never to be behind, so
// that every second is thought about, as it would be in real time.
struct Watched(Ears, Sender<()>, Vec<Duration>);
impl Engine for Watched {
    fn hear(&mut self, audio: &[f32], _: bool) -> Result<Option<Decision>, String> {
        let began = Instant::now();
        let decision = self.0.hear(audio, false)?;
        if decision.is_some() {
            self.2.push(began.elapsed());
            let _ = self.1.send(());
        }
        Ok(decision)
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.2.sort_unstable();
        let n = self.2.len();
        if n > 0 {
            let (usual, slow) = (self.2[n / 2], self.2[n * 95 / 100]);
            println!("a second's work took {usual:.0?}, one in twenty over {slow:.0?}; ended with {:?}", self.0.pace.effort);
        }
    }
}

// A recorded service, from sound to the event the operator window gets.
//   FOLLOW_DATA=... FOLLOW_MODEL=file[,smaller] [FOLLOW_OUT=file] [FOLLOW_PLAN=1,2] [FOLLOW_SPAN=1400-2262] \
//     cargo test --release --features follow -- --ignored --nocapture a_recorded_service
#[test]
#[ignore]
fn a_recorded_service_reaches_the_operator_window() {
    use tauri::Listener;
    let _db = crate::db::test_util::setup_temp_db();
    let ids: Vec<i64> = bench_songs().iter().map(|s| add(&s.title, &s.verses)).collect();
    let span = std::env::var("FOLLOW_SPAN").unwrap_or("1400-2262".into());
    let (from, to) = span.split_once('-').map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap())).unwrap();
    let sound = bench_sound("mar")[from * RATE..to * RATE].to_vec();
    let models = std::env::var("FOLLOW_MODEL").expect("FOLLOW_MODEL names the model file, or two with a comma");
    let models: Vec<PathBuf> = models.split(',').map(PathBuf::from).collect();
    let plan: Vec<usize> = std::env::var("FOLLOW_PLAN")
        .map(|p| p.split(',').map(|i| i.parse().unwrap()).collect())
        .unwrap_or_default();
    let collection = (!plan.is_empty()).then(|| {
        let conn = crate::db::get_connection().unwrap();
        conn.execute("INSERT INTO setlists (name) VALUES ('Sunday')", []).unwrap();
        conn.last_insert_rowid()
    });
    for i in &plan {
        crate::collections::add_item_to_collection(collection.unwrap(), "song", Some(ids[*i]), None).unwrap();
    }

    let app = tauri::test::mock_app();
    let operator = tauri::WebviewWindowBuilder::new(&app, "operator", Default::default()).build().unwrap();
    let (send, events) = channel();
    let ended = send.clone();
    operator.listen("follow-decision", move |e| {
        let _ = send.send(Ok(e.payload().to_string()));
    });
    operator.listen("follow-stopped", move |e| {
        let _ = ended.send(Err(e.payload().to_string()));
    });

    let (done, wait) = channel();
    let done = Mutex::new(done);
    let follow = Arc::new(Follow::new(Ok(Some(Installed {
        name: "Whisper".into(),
        microphones: Box::new(Recording { sound: Mutex::new(Some(sound)), done: Mutex::new(Some(wait)) }),
        engine: Box::new(move |collection| {
            Ok(Box::new(Watched(make(&models, collection)?, done.lock().unwrap().clone(), vec![])))
        }),
    }))));
    let started = Instant::now();
    follow.start(None, collection, super::super::tell_operator(app.handle().clone())).unwrap();

    let (mut n, mut last, mut log) = (0, None, vec![]);
    let (mut read, mut verses) = (serde_json::Value::Null, vec![]);
    let why = loop {
        match events.recv_timeout(Duration::from_secs(120)).expect("the operator window hears of it") {
            Err(why) => break why,
            Ok(payload) => {
                n += 1;
                let d: serde_json::Value = serde_json::from_str(&payload).unwrap();
                if d["bible"] != read {
                    read = d["bible"].clone();
                    println!("{}:{:02} {read}", (from + n) / 60, (from + n) % 60);
                    if !read.is_null() {
                        verses.push((from + n, read.clone()));
                    }
                }
                let slide = d["song_id"].as_i64().zip(d["verse_index"].as_u64());
                if slide.is_some() && slide != last {
                    last = slide;
                    let (id, verse) = slide.unwrap();
                    let place = ids.iter().position(|&x| x == id).unwrap();
                    let t = (from + n) as f64;
                    println!("{}:{:02} song {place}, slide {verse}, p={:.2}", t as u32 / 60, t as u32 % 60, d["confidence"].as_f64().unwrap());
                    log.push((t, place, verse, d["confidence"].as_f64().unwrap()));
                }
            }
        }
    };
    let took = started.elapsed().as_secs_f64();
    println!("{n} decisions, {} slides, {} verses, {why}; {} s heard in {took:.0} s", log.len(), verses.len(), to - from);
    if let Some(out) = std::env::var_os("FOLLOW_OUT") {
        std::fs::write(out, serde_json::to_string(&log).unwrap()).unwrap();
    }
    assert!(n + 5 >= to - from && log.len() + verses.len() > 0);
}

