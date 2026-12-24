use super::*;
use std::time::Instant;

fn follower() -> Follower {
    Follower::new(Bible::new(crate::bible::KJV_JSON).unwrap(), Settings::default())
}

fn name(b: &Bible, r: Ref) -> String {
    format!("{} {}:{}", b.names[r.0], r.1, r.2)
}

fn text(b: &Bible, book: &str, chapter: u32, verse: u32) -> String {
    let kjv: serde_json::Value = serde_json::from_str(crate::bible::KJV_JSON).unwrap();
    let code = &b.codes[b.names.iter().position(|n| n == book).unwrap()];
    kjv["bible"][code][chapter.to_string()][verse.to_string()].as_str().unwrap().replace(['[', ']'], "")
}

// Said at two and a half words a second: the window of the last 6 s, each second.
pub fn windows(said: &str) -> Vec<String> {
    let words: Vec<&str> = said.split_whitespace().collect();
    let seconds = (words.len() as f64 / 2.5).ceil() as usize + 3;
    (1..=seconds)
        .map(|t| {
            let upto = words.len().min(t * 5 / 2);
            words[upto.min((t.max(6) - 6) * 5 / 2)..upto].join(" ")
        })
        .collect()
}

fn shown(f: &mut Follower, t: &mut f64, said: &str, gate: bool) -> Vec<(Kind, String)> {
    let mut out = vec![];
    for w in windows(said) {
        *t += 1.0;
        out.extend(f.update(*t, &w, gate).into_iter().map(|e| (e.kind, name(&f.bible, e.at))));
    }
    out
}

#[test]
fn numbers_are_read_as_they_are_said() {
    let numbers = |s: &str| tokens(s).iter().filter_map(Token::number).collect::<Vec<_>>();
    assert_eq!(numbers("twenty one, one hundred and nineteen; one hundred and five verse 3"), [21, 119, 105, 3]);
    assert_eq!(numbers("the 21st, 1,189 and 3:16"), [21, 1189, 3, 16]);
    assert_eq!(tokens("1st Kings"), [Token::Word("1st".into()), Token::Word("kings".into())]);
    assert_eq!(numbers("99999999999999999999999999"), [i64::MAX]);
    assert_eq!(spoken("the 700 and 1,005 men"), "the  seven hundred  and  one thousand five  men");
    assert_eq!(spell(342), "three hundred and forty two");
}

#[test]
fn references_are_understood_in_the_ways_they_are_announced() {
    let b = follower().bible;
    let open = Some((42, 3)); // John 3
    for (said, expected) in [
        ("John 3 16", "John 3:16"),
        ("John 316.", "John 3:16"),
        ("the gospel of John chapter three verse sixteen", "John 3:16"),
        ("turn to first Kings chapter twenty one verse 25", "1 Kings 21:25"),
        ("verse 25 of 1st Kings chapter 21", "1 Kings 21:25"),
        ("to Corinthians 5 17", "2 Corinthians 5:17"),
        ("Psalm one nineteen verse 105", "Psalms 119:105"),
        ("Jude 3", "Jude 1:3"),
        ("Songs of Solomon 2 verse 1", "Song of Solomon 2:1"),
        ("chapter 4 of the book of Romans", "Romans 4:0"),
        ("Filippians chapter 4 verse 13", "Philippians 4:13"),
        ("verse 34", "John 3:34"),
        ("chapter 10, we start in the first verse", "John 10:0, John 10:1"),
        // None of these is one.
        ("Jude 30", ""),
        ("John 999", ""),
        ("mark my words", ""),
        ("there were 12 of them, and 3 went home", ""),
        ("from verse one all the way to verse three", "John 3:1"),
        ("chapter 99999999999999999999 verse 99999999999999999999", ""),
    ] {
        let found: Vec<String> = b.refs(said, open).iter().map(|a| name(&b, a.at)).collect();
        assert_eq!(found.join(", "), expected, "{said}");
    }
}

#[test]
fn an_announced_verse_comes_up_and_reading_on_moves_on() {
    let (mut f, mut t) = (follower(), 0.0);
    let read: Vec<String> = (1..=4).map(|v| text(&f.bible, "Psalms", 23, v)).collect();
    let said = format!("let us read from Psalm 23 verse 1 {}", read.join(" "));
    let shown = shown(&mut f, &mut t, &said, false);
    let names: Vec<&str> = shown.iter().map(|x| x.1.as_str()).collect();
    assert_eq!(names, ["Psalms 23:0", "Psalms 23:1", "Psalms 23:2", "Psalms 23:3", "Psalms 23:4"]);
    assert_eq!((shown[0].0, shown[1].0), (Kind::Chapter, Kind::Verse));
    assert!(shown[2..].iter().all(|x| x.0 == Kind::Read));
    // It is the verse that is up for a minute after it was last heard.
    assert_eq!(f.current(t).map(|r| r.2), Some(4));
    assert_eq!(f.current(t + 61.0), None);
}

#[test]
fn a_verse_read_without_being_announced_is_found_even_if_misheard() {
    let (mut f, mut t) = (follower(), 0.0);
    let said = text(&f.bible, "Isaiah", 53, 5).replace("bruised", "brews").replace("chastisement", "just is meant");
    assert_eq!(shown(&mut f, &mut t, &said, false), [(Kind::Read, "Isaiah 53:5".to_string())]);
}

#[test]
fn talk_shows_nothing_a_chapter_alone_is_not_a_verse_and_singing_is_no_reading() {
    let (mut f, mut t) = (follower(), 0.0);
    let talk = "good morning everybody it is wonderful to see so many of you here today and after the service there will \
        be tea and cake in the hall so please stay and say hello to somebody you have not met before";
    assert_eq!(shown(&mut f, &mut t, talk, false), []);
    let chapter = "please open your Bibles with me at Romans chapter 8 and keep them open";
    assert_eq!(shown(&mut f, &mut t, chapter, false), [(Kind::Chapter, "Romans 8:0".to_string())]);
    let verse = text(&f.bible, "John", 3, 16);
    assert_eq!(shown(&mut f, &mut t, &format!("John 3 verse 16 {verse}"), true), []);
}

// ---- Against the bench ------------------------------------------------------

// Compares with what tests/follow-parity.py wrote. The files named made-*.json need no recording: readings and references put together from the KJV.
//   PARITY=folder cargo test --release --features follow -- --ignored --nocapture verses_parity
#[test]
#[ignore]
fn verses_parity_with_the_bench() {
    let folder = std::path::PathBuf::from(std::env::var_os("PARITY").expect("PARITY names the folder follow-parity.py wrote to"));
    let read = |file: &std::path::Path| -> serde_json::Value { serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap() };
    let began = Instant::now();
    let b = follower().bible;
    println!("the Bible was ready in {:.0?}", began.elapsed());

    let refs = read(&folder.join("made-references.json"));
    let refs = refs.as_array().unwrap();
    let mut found = 0;
    for r in refs {
        let ctx: Option<(usize, u32)> = serde_json::from_value(r["ctx"].clone()).unwrap();
        let theirs: Vec<(Ref, bool, bool)> = serde_json::from_value(r["refs"].clone()).unwrap();
        let ours: Vec<(Ref, bool, bool)> =
            b.refs(r["text"].as_str().unwrap(), ctx).iter().map(|a| (a.at, a.sure, a.cut)).collect();
        assert_eq!(ours, theirs, "{} with {ctx:?} open", r["text"]);
        found += ours.len();
    }
    println!("{} made-up texts, the same {found} references", refs.len());

    let mut files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    for file in files.iter().filter(|f| f.to_string_lossy().ends_with(".verses.json")) {
        let mut f = follower();
        let theirs = read(file);
        let (mut events, mut rows, mut slowest) = (vec![], 0, 0f64);
        let began = Instant::now();
        for row in theirs["rows"].as_array().unwrap() {
            let (t, text, gate): (f64, String, bool) = serde_json::from_value(row.clone()).unwrap();
            let one = Instant::now();
            for e in f.update(t, &text, gate) {
                let kind = format!("{:?}", e.kind).to_lowercase();
                events.push((t, kind, e.at, e.score));
            }
            slowest = slowest.max(one.elapsed().as_secs_f64());
            rows += 1;
        }
        let took = began.elapsed().as_secs_f64();
        let theirs: Vec<(f64, String, Ref, f64)> = serde_json::from_value(theirs["events"].clone()).unwrap();
        let same = |(a, b): (&(f64, String, Ref, f64), &(f64, String, Ref, f64))| {
            (a.0, &a.1, a.2) == (b.0, &b.1, b.2) && (a.3 - b.3).abs() < 0.11
        };
        let identical = events.iter().zip(&theirs).filter(|p| same(*p)).count();
        println!(
            "{}: {rows} rows, {identical} of {} events identical (we have {}); {:.1} ms a row, at most {:.0} ms",
            file.file_name().unwrap().to_string_lossy(), theirs.len(), events.len(),
            took * 1e3 / rows as f64, slowest * 1e3,
        );
        assert!(identical == theirs.len() && events.len() == theirs.len());
    }
}
