// Which Bible verse is being announced, or read aloud? Rough text in, verses
// out.
//
// This is research/follow/bible.py in Rust, kept line for line where it can be,
// with its settings under the names they have there (see decide.rs, which is the
// same for songs, for why). It differs in one thing: a verse that is not in the
// Bible (Jude 30) stops the Python, and here it is not a verse.
//
//   Bible      every verse's words and word pairs, and how telling each one is
//   refs       references in spoken text: "first kings twenty one verse three"
//   Ear        overlapping windows of heard text joined into one running text
//   Follower   the live loop: one window of heard text in, a new verse out

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Settings {
    // bible.py, P
    pub open: f64,
    pub margin: f64,
    pub chap: f64,
    pub next: f64,
    pub run: usize,
    pub words: usize,
    pub cwords: usize,
    pub keep: f64,
    pub ctxbonus: f64,
    pub follow: f64,
    pub span: f64,
    pub look: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            open: 24.0, margin: 5.0, chap: 13.0, next: 10.0, run: 3, words: 6, cwords: 4, keep: 600.0,
            ctxbonus: 5.0, follow: 60.0, span: 18.0, look: 10.0,
        }
    }
}

// Book (0 to 65), chapter, verse. Verse 0: the chapter as a whole.
pub type Ref = (usize, u32, u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    // Announced, but nothing to show yet.
    Chapter,
    // Announced.
    Verse,
    // Heard being read.
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub kind: Kind,
    pub at: Ref,
    pub score: f64,
}

// ---- Words ------------------------------------------------------------------

// The recogniser writes today's English for the old.
fn modern(w: &str) -> &str {
    match w {
        "ye" | "thee" | "thou" => "you",
        "thy" | "thine" => "your",
        "hath" | "has" | "had" => "have",
        "doth" | "does" | "did" => "do",
        "saith" | "says" | "said" => "say",
        "spake" | "spoke" => "speak",
        "unto" => "to",
        "shalt" => "shall",
        "wilt" => "will",
        "art" => "are",
        "upon" => "on",
        "mine" => "my",
        "came" => "come",
        "knoweth" => "know",
        "an" => "a",
        "savior" => "saviour",
        "wast" => "was",
        "wert" => "were",
        "toward" => "towards",
        "whosoever" => "whoever",
        "honor" => "honour",
        "labor" => "labour",
        _ => w,
    }
}

fn stem(w: &str) -> String {
    let w = w.replace('\'', "");
    let mut w = modern(&w);
    let plural = |w: &str| w.ends_with('s') && !w.ends_with("ss");
    if w.len() > 5 {
        match ["eth", "ing", "est", "ed", "es"].iter().find_map(|e| w.strip_suffix(e)) {
            Some(rest) => w = rest,
            None if plural(w) => w = &w[..w.len() - 1],
            None => {}
        }
    } else if w.len() > 3 && plural(w) {
        w = &w[..w.len() - 1];
    }
    if w.len() > 4 { w.strip_suffix('e').unwrap_or(w) } else { w }.to_string()
}

fn lower(s: &str) -> String {
    s.to_lowercase().replace('’', "'")
}

fn words(s: &str) -> Vec<String> {
    let s = lower(s).replace(['[', ']'], "");
    s.split(|c: char| !(c.is_ascii_lowercase() || c == '\'')).filter(|w| !w.is_empty()).map(String::from).collect()
}

fn lev(a: &[u8], b: &[u8]) -> usize {
    let mut p: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut q = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            q.push((p[j + 1] + 1).min(q[j] + 1).min(p[j] + (x != y) as usize));
        }
        p = q;
    }
    p[b.len()]
}

fn sound(w: &str) -> String {
    let mut w = w.to_string();
    for (a, b) in [
        ("ph", "f"), ("ck", "k"), ("c", "k"), ("z", "s"), ("gh", "g"), ("kh", "k"), ("ch", "k"), ("y", "i"),
        ("oo", "u"), ("ee", "i"),
    ] {
        w = w.replace(a, b);
    }
    // Of each pair of the same letter, one.
    let (w, mut out, mut i) = (w.as_bytes(), String::new(), 0);
    while i < w.len() {
        out.push(w[i] as char);
        i += if w.get(i + 1) == Some(&w[i]) { 2 } else { 1 };
    }
    out
}

// 0 to 1. A wrong vowel counts half.
fn like(a: &str, b: &str) -> f64 {
    let vowels_alike = |w: &str| {
        let mut out: Vec<u8> = vec![];
        let mut in_vowels = false;
        for c in w.bytes() {
            let vowel = b"aeiou".contains(&c);
            if !(vowel && in_vowels) {
                out.push(if vowel { b'a' } else { c });
            }
            in_vowels = vowel;
        }
        out
    };
    let (a, b) = (sound(a), sound(b));
    let n = a.len().max(b.len()).max(1);
    let wrong = lev(a.as_bytes(), b.as_bytes()) + lev(&vowels_alike(&a), &vowels_alike(&b));
    1.0 - wrong as f64 / 2.0 / n as f64
}

// ---- Numbers ----------------------------------------------------------------

const ONE: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TEN: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

fn one(w: &str) -> Option<i64> {
    ONE.iter().position(|x| *x == w).map(|i| i as i64)
}

fn ten(w: &str) -> Option<i64> {
    TEN.iter().position(|x| *x == w).map(|i| 10 * (i as i64 + 2))
}

fn ordinal(w: &str) -> Option<i64> {
    match w {
        "first" | "1st" => Some(1),
        "second" | "2nd" => Some(2),
        "third" | "3rd" => Some(3),
        _ => None,
    }
}

// 700: "seven hundred". The recogniser writes digits, the KJV words.
fn spell(n: usize) -> String {
    if n >= 1000 {
        let rest = if n % 1000 > 0 { format!(" {}", spell(n % 1000)) } else { String::new() };
        return format!("{} thousand{rest}", spell(n / 1000));
    }
    if n >= 100 {
        let rest = if n % 100 > 0 { format!(" and {}", spell(n % 100)) } else { String::new() };
        return format!("{} hundred{rest}", spell(n / 100));
    }
    if n < 20 {
        return ONE[n].into();
    }
    let rest = if n % 10 > 0 { format!(" {}", spell(n % 10)) } else { String::new() };
    format!("{}{rest}", TEN[n / 10 - 2])
}

// Every "digit, separator, digits" in turn, none overlapping.
fn between_digits(s: &str, separators: &[char], digits: usize, put: impl Fn(char) -> &'static str) -> String {
    let c: Vec<char> = s.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        out.push(c[i]);
        let after = i + 2..i + 2 + digits;
        if digit(i) && c.get(i + 1).is_some_and(|x| separators.contains(x)) && after.clone().all(digit) {
            out.push_str(put(c[i + 1]));
            out.extend(&c[after.clone()]);
            i = after.end;
        } else {
            i += 1;
        }
    }
    out
}

fn spoken(s: &str) -> String {
    let s = between_digits(s, &[','], 3, |_| "");
    let (mut out, mut number) = (String::new(), String::new());
    for c in s.chars().map(Some).chain([None]) {
        let digit = c.filter(char::is_ascii_digit);
        if !number.is_empty() && (digit.is_none() || number.len() == 6) {
            out.push_str(&format!(" {} ", spell(number.parse().unwrap_or(0))));
            number.clear();
        }
        match digit {
            Some(d) => number.push(d),
            None => out.extend(c),
        }
    }
    out
}

// ---- Announced references ---------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(i64),
    Word(String),
}

impl Token {
    fn word(&self) -> &str {
        match self {
            Token::Word(w) => w,
            Token::Number(_) => "",
        }
    }
    fn number(&self) -> Option<i64> {
        match self {
            Token::Number(n) => Some(*n),
            Token::Word(_) => None,
        }
    }
    fn is(&self, words: &[&str]) -> bool {
        words.contains(&self.word())
    }
    // Words that may stand between a book, its chapter and its verse.
    fn fill(&self) -> bool {
        self.is(&[
            "the", "book", "of", "in", "from", "and", "at", "to", "down", "starting", "beginning", "reading", "with",
            "his", "st", "saint", "into", "letter", "gospel", "according", "epistle", "us", "read", "let",
        ])
    }
}

const VERSE: [&str; 2] = ["verse", "verses"];

fn tokens(s: &str) -> Vec<Token> {
    let c: Vec<char> = lower(s).chars().collect();
    // "21st" is 21; only 1st, 2nd and 3rd keep their endings (1st Kings).
    let (mut plain, mut i) = (String::new(), 0);
    while i < c.len() {
        let run = c[i..].iter().take_while(|x| x.is_ascii_digit()).count();
        if run == 0 {
            plain.push(c[i]);
            i += 1;
            continue;
        }
        let number: String = c[i..i + run].iter().collect();
        plain.push_str(&number);
        i += run;
        let end: String = c[i..].iter().take(2).collect();
        let whole = !c.get(i + 2).is_some_and(|x| x.is_alphanumeric() || *x == '_');
        if ["st", "nd", "rd", "th"].contains(&end.as_str()) && whole {
            if ordinal(&format!("{number}{end}")).is_some() {
                plain.push_str(&end);
            }
            i += 2;
        }
    }
    let plain = between_digits(&plain, &[':', '.'], 1, |_| " : ");
    let c: Vec<char> = between_digits(&plain, &[','], 1, |_| "").chars().collect();

    let (mut raw, mut i) = (vec![], 0);
    while i < c.len() {
        let while_ = |ok: fn(&char) -> bool| c[i..].iter().take_while(|x| ok(x)).count();
        let mut n = while_(|x| x.is_ascii_lowercase() || *x == '\'');
        if n == 0 {
            n = while_(char::is_ascii_digit);
            let end: String = c[i + n..].iter().take(2).collect();
            if n > 0 && ["st", "nd", "rd"].contains(&end.as_str()) {
                n += 2;
            }
        }
        if n == 0 && ":.?!;".contains(c[i]) {
            n = 1;
        }
        if n > 0 {
            raw.push(c[i..i + n].iter().collect::<String>());
        }
        i += n.max(1);
    }

    let (mut out, mut i) = (vec![], 0);
    let at = |i: usize| raw.get(i).map_or("", |w| w.as_str());
    let unit = |i: usize| one(at(i)).filter(|v| (1..10).contains(v));
    while i < raw.len() {
        let w = at(i);
        i += 1;
        if w.bytes().all(|b| b.is_ascii_digit()) {
            // Too long for a number is too long for a chapter.
            out.push(Token::Number(w.parse().unwrap_or(i64::MAX)));
            continue;
        }
        let Some(mut v) = one(w).or(ten(w)) else {
            out.push(Token::Word(w.into()));
            continue;
        };
        if let (Some(_), Some(more)) = (ten(w), unit(i)) {
            v += more;
            i += 1;
        }
        if at(i) == "hundred" {
            v *= 100;
            i += 1;
            if at(i) == "and" {
                i += 1;
            }
            if let Some(tens) = ten(at(i)) {
                v += tens;
                i += 1;
                if let Some(more) = unit(i) {
                    v += more;
                    i += 1;
                }
            } else if let Some(more) = one(at(i)) {
                v += more;
                i += 1;
            }
        }
        out.push(Token::Number(v));
    }
    out
}

// Other ways to say, or to mishear, a book's name.
fn alias(w: &str) -> &str {
    match w {
        "psalm" => "psalms",
        "revelations" => "revelation",
        "song of songs" | "songs of solomon" => "song of solomon",
        "hebrew" => "hebrews",
        "corinthian" => "corinthians",
        "galatian" => "galatians",
        "roman" => "romans",
        "ephesian" => "ephesians",
        "colossian" => "colossians",
        "philippian" => "philippians",
        "proverb" => "proverbs",
        "act" => "acts",
        "ecclesiastics" => "ecclesiastes",
        "king" => "kings",
        "chronicle" => "chronicles",
        "thessalonian" => "thessalonians",
        "peters" => "peter",
        _ => w,
    }
}

// Everyday words and names: these need "chapter", or a verse.
const SHY: [&str; 26] = [
    "numbers", "acts", "act", "job", "mark", "judges", "king", "kings", "ruth", "james", "roman", "hebrew", "proverb",
    "joel", "amos", "daniel", "titus", "esther", "joshua", "samuel", "peter", "timothy", "john", "luke", "matthew",
    "jude",
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Announced {
    at: Ref,
    // Said in full, not completed from what was open before.
    sure: bool,
    // Its number is the last thing heard: there may be more of it to come.
    cut: bool,
}

// ---- The Bible --------------------------------------------------------------

type Word = u32;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Aligned {
    score: f64,
    // The first and last heard word that belong to the verse.
    first: usize,
    last: usize,
    matched: usize,
    run: usize,
}

pub struct Bible {
    pub codes: Vec<String>,
    names: Vec<String>,
    // Every word met, in the Bible or since heard, by its stem.
    ids: HashMap<String, Word>,
    stems: Vec<String>,
    // How telling a word is. Only for the Bible's own, which come first.
    idf: Vec<f64>,
    verses: Vec<Vec<Word>>,
    refs: Vec<Ref>,
    at: HashMap<Ref, usize>,
    // How many verses a chapter has, and how many chapters a book.
    nv: HashMap<(usize, u32), u32>,
    nc: Vec<u32>,
    // Which verses have a word, and which a pair of words (sorted).
    with_word: Vec<Vec<u32>>,
    with_pair: Vec<(Word, Word, u32)>,
    // "kings" -> 1: First Kings, 2: Second Kings. Without a number: 0.
    base: BTreeMap<String, BTreeMap<i64, usize>>,
    // Which words sound alike, as far as it was asked.
    alike: HashMap<(Word, Word), bool>,
}

impl Bible {
    // `json`: src-tauri/kjv.json.
    pub fn new(json: &str) -> Result<Self, String> {
        #[derive(serde::Deserialize)]
        struct Kjv {
            books: Vec<String>,
            names: HashMap<String, String>,
            bible: HashMap<String, BTreeMap<String, HashMap<String, String>>>,
        }
        let kjv: Kjv = serde_json::from_str(json).map_err(|e| format!("The Bible could not be read ({e})"))?;
        let mut b = Bible {
            names: kjv.books.iter().map(|c| kjv.names.get(c).unwrap_or(c).clone()).collect(),
            codes: kjv.books,
            ids: HashMap::new(),
            stems: vec![],
            idf: vec![],
            verses: vec![],
            refs: vec![],
            at: HashMap::new(),
            nv: HashMap::new(),
            nc: vec![],
            with_word: vec![],
            with_pair: vec![],
            base: BTreeMap::new(),
            alike: HashMap::new(),
        };
        // Few words are met often: their stems are worked out once.
        let mut known: HashMap<String, Word> = HashMap::new();
        for (book, code) in b.codes.clone().iter().enumerate() {
            let mut chapters: Vec<(u32, Vec<(u32, &String)>)> = vec![];
            for (chapter, verses) in kjv.bible.get(code).into_iter().flatten() {
                let number = |n: &String| n.parse::<u32>().map_err(|e| format!("The Bible has a wrong number ({e})"));
                let mut in_it = vec![];
                for (verse, text) in verses {
                    in_it.push((number(verse)?, text));
                }
                in_it.sort_unstable();
                chapters.push((number(chapter)?, in_it));
            }
            chapters.sort_unstable();
            b.nc.push(chapters.len() as u32);
            for (chapter, verses) in chapters {
                b.nv.insert((book, chapter), verses.len() as u32);
                for (verse, text) in verses {
                    b.at.insert((book, chapter, verse), b.verses.len());
                    b.refs.push((book, chapter, verse));
                    let words = words(text);
                    let ids = words.into_iter().map(|w| match known.get(&w) {
                        Some(&id) => id,
                        None => {
                            let id = b.id(stem(&w));
                            known.insert(w, id);
                            id
                        }
                    });
                    let ids = ids.collect();
                    b.verses.push(ids);
                }
            }
        }
        b.with_word = vec![vec![]; b.stems.len()];
        for (i, verse) in b.verses.iter().enumerate() {
            for &w in verse {
                if b.with_word[w as usize].last() != Some(&(i as u32)) {
                    b.with_word[w as usize].push(i as u32);
                }
            }
            b.with_pair.extend(verse.windows(2).map(|p| (p[0], p[1], i as u32)));
        }
        b.with_pair.sort_unstable();
        b.with_pair.dedup();
        b.with_pair.shrink_to_fit();
        b.idf = b.with_word.iter().map(|v| (b.verses.len() as f64 / v.len() as f64).ln().min(8.0)).collect();
        // Too common to look anything up by.
        b.with_word.iter_mut().filter(|v| v.len() >= 2500).for_each(|v| *v = vec![]);
        for (i, name) in b.names.iter().enumerate() {
            let name = name.to_lowercase();
            let (number, bare) = match name.split_once(' ') {
                Some((n, bare)) if n.len() == 1 && n.as_bytes()[0].is_ascii_digit() => (n.parse().unwrap_or(0), bare),
                _ => (0, name.as_str()),
            };
            b.base.entry(bare.into()).or_default().insert(number, i);
        }
        Ok(b)
    }

    fn id(&mut self, stem: String) -> Word {
        let next = self.stems.len() as Word;
        *self.ids.entry(stem).or_insert_with_key(|stem| {
            self.stems.push(stem.clone());
            next
        })
    }

    fn idf(&self, w: Word) -> f64 {
        self.idf.get(w as usize).copied().unwrap_or(0.0)
    }

    // 1 for the same word, .55 for one that sounds like it, or 0.
    fn sim(&mut self, a: Word, b: Word) -> f64 {
        if a == b {
            return 1.0;
        }
        let (x, y) = (&self.stems[a as usize], &self.stems[b as usize]);
        if x.len() < 4 || y.len() < 4 {
            return 0.0;
        }
        if *self.alike.entry((a, b)).or_insert_with(|| like(x, y) >= 0.66) { 0.55 } else { 0.0 }
    }

    // The book whose name starts here: its bare name, how many words that
    // took, and whether it was heard exactly.
    fn book(&self, tok: &[Token], i: usize, fuzzy: bool) -> Option<(&str, usize, bool)> {
        let Token::Word(w) = &tok[i] else { return None };
        if let Some(three) = tok.get(i..i + 3) {
            let three = three.iter().map(Token::word).collect::<Vec<_>>().join(" ");
            if let Some((name, _)) = self.base.get_key_value(alias(&three)).filter(|_| three.contains(" of ")) {
                return Some((name, 3, true));
            }
        }
        let w = alias(w);
        if let Some((name, _)) = self.base.get_key_value(w) {
            return Some((name, 1, true));
        }
        if !fuzzy || w.len() < 5 {
            return None;
        }
        let mut best: Option<(f64, &str)> = None;
        // In order of name, and the last of equals wins.
        for name in self.base.keys().filter(|b| !b.contains(' ')) {
            let q = like(w, name);
            if best.is_none_or(|(most, _)| q >= most) {
                best = Some((q, name));
            }
        }
        best.filter(|(q, _)| *q >= 0.6).map(|(q, name)| (name, 1, q == 1.0))
    }

    fn valid(&self, book: usize, chapter: i64, verse: i64) -> bool {
        u32::try_from(chapter)
            .ok()
            .and_then(|chapter| self.nv.get(&(book, chapter)))
            .is_some_and(|&last| (0..=last as i64).contains(&verse))
    }

    // All references announced in the text, in order. `ctx`, the chapter that
    // is open, completes "verse 34".
    fn refs(&self, text: &str, mut ctx: Option<(usize, u32)>) -> Vec<Announced> {
        let tok = tokens(text);
        let n = tok.len();
        let number_at = |j: usize| tok.get(j).and_then(Token::number);
        // The next number, after words that say nothing, and where it ends.
        let num = |j: usize| {
            let mut k = j;
            while k < n && k < j + 3 && tok[k].fill() {
                k += 1;
            }
            number_at(k).map(|v| (v, k + 1))
        };
        // Past one of these words, if it comes next.
        let after = |j: usize, names: &[&str], lim: usize| {
            let mut k = j;
            while k < n && k < j + lim && (tok[k].fill() || tok[k].is(&["."])) {
                k += 1;
            }
            (k < n && tok[k].is(names)).then_some(k + 1)
        };
        let verse = |j: usize| {
            let q = after(j, &["verse", "verses", "vers", ":", "first"], 5)?;
            if tok[q - 1].is(&["first"]) {
                return number_at(q).map(|v| (v, q + 1)); // "first two" is "verse two"
            }
            num(q).filter(|(v, _)| *v != 0)
        };
        let at = |book: usize, chapter: i64, verse: i64| (book, chapter as u32, verse as u32);
        let mut out: Vec<Announced> = vec![];
        let mut i = 0;
        while i < n {
            // Where the reference ends, what it is, and whether that is sure.
            let mut hit: Option<(usize, Ref, bool)> = None;
            // Only trust a misheard name when "chapter N" follows straight after it.
            let fuzzy = i + 2 < n
                && tok[i + 1].is(&["chapter"])
                && number_at(i + 2).is_some()
                && !tok[i].fill()
                && !tok[i].is(&[
                    "this", "that", "next", "last", "same", "another", "every", "which", "where", "there",
                ]);
            if let Some((key, used, exact)) = self.book(&tok, i, fuzzy) {
                let d = &self.base[key];
                let before = i.checked_sub(1).map(|k| &tok[k]);
                let numbered = ["corinthians", "timothy", "samuel", "thessalonians", "chronicles"].contains(&key);
                // "to Corinthians" is Second Corinthians.
                let misheard = numbered && before.is_some_and(|t| t.is(&["to", "too"]));
                let which = if misheard {
                    Some(2)
                } else {
                    before.and_then(|t| t.number().or_else(|| ordinal(t.word())))
                };
                let mut book = which.and_then(|o| d.get(&o)).or_else(|| d.get(&0)).copied();
                let j = i + used;
                let (mut c, mut strong, mut e) = (None, false, j);
                if let Some(p) = after(j, &["chapter", "chapters"], 3) {
                    e = p;
                    if let Some((v, end)) = num(p) {
                        (c, strong, e) = (Some(v), true, end);
                    }
                } else if let Some(v) = number_at(j) {
                    (c, e) = (Some(v), j + 1);
                }
                if let (true, Some(1), Some(v @ 10..=50)) = (key == "psalms", c, number_at(e)) {
                    (c, e) = (Some(100 + v), e + 1); // "Psalm one nineteen"
                }
                let c = c.filter(|c| *c != 0);
                if book.is_none() && c.is_some() {
                    book = ctx.map(|open| open.0).filter(|open| d.values().any(|b| b == open));
                }
                if let (Some(b), Some(mut c)) = (book, c) {
                    if self.nc[b] == 1 && !strong {
                        if self.valid(b, 1, c) {
                            hit = Some((e, at(b, 1, c), true)); // Jude 3
                        }
                    } else {
                        let mut v = verse(e);
                        if v.is_none() {
                            // "three sixteen"
                            v = number_at(e).filter(|&v| v != 0 && self.valid(b, c, v)).map(|v| (v, e + 1));
                        }
                        if v.is_none() && !strong && c > self.nc[b] as i64 && c >= 11 {
                            // "John 316"
                            for tens in [100, 10] {
                                let (x, y) = (c / tens, c % tens);
                                if x != 0 && y != 0 && self.valid(b, x, y) {
                                    (c, v) = (x, Some((y, e)));
                                    break;
                                }
                            }
                        }
                        if let Some((v, end)) = v.filter(|(v, _)| *v != 0 && self.valid(b, c, *v)) {
                            hit = Some((end, at(b, c, v), true));
                        } else if self.valid(b, c, 0) && (strong || !tok[i].is(&SHY)) {
                            hit = Some((e, at(b, c, 0), strong || exact));
                        }
                    }
                    if let Some((end, r, _)) = hit {
                        // "verse 25 of 1st Kings 21"
                        let mut k = i as i64 - 1 - (i > 0 && !misheard) as i64;
                        while k >= 0 && tok[k as usize].fill() && i as i64 - k < 6 {
                            k -= 1;
                        }
                        let of = tok[(k + 1) as usize..i].iter().any(|t| t.is(&["of", "in"]));
                        let said = (of && k >= 1 && tok[k as usize - 1].is(&VERSE)).then(|| number_at(k as usize));
                        if let Some(v) = said.flatten().filter(|&v| self.valid(b, c, v)) {
                            if r.2 != 0 && r.2 as i64 != v {
                                i = end.max(i + 1); // two different verses at once: misheard
                                continue;
                            }
                            hit = Some((e, at(b, c, v), true));
                        }
                    }
                }
                if let Some((_, r, _)) = hit {
                    ctx = Some((r.0, r.1));
                }
            } else if let (true, Some(c)) = (tok[i].is(&["chapter"]), number_at(i + 1)) {
                // "chapter 4 of the book of Romans"
                for k in i + 2..n.min(i + 7) {
                    if tok[k].fill() || ordinal(tok[k].word()).is_some() {
                        continue;
                    }
                    let of = tok[i + 2..k].iter().any(|t| t.is(&["of"]));
                    if let Some((key, used, _)) = if of { self.book(&tok, k, false) } else { None } {
                        let o = tok[k - 1].number().or_else(|| ordinal(tok[k - 1].word()));
                        let d = &self.base[key];
                        let b = o.and_then(|o| d.get(&o)).or_else(|| d.get(&0)).copied();
                        if let Some(b) = b.filter(|&b| self.valid(b, c, 0)) {
                            let v = verse(k + used);
                            let e = v.map_or(k + used, |v| v.1);
                            let v = v.map_or(0, |v| v.0);
                            hit = Some((e, at(b, c, if self.valid(b, c, v) { v } else { 0 }), true));
                        }
                    }
                    break;
                }
                if let (None, Some((b, _))) = (hit, ctx.filter(|open| self.valid(open.0, c, 0))) {
                    let (v, e) = verse(i + 2).unwrap_or((0, i + 2));
                    hit = Some((e, at(b, c, if self.valid(b, c, v) { v } else { 0 }), false));
                }
                if let Some((_, r, _)) = hit {
                    ctx = Some((r.0, r.1));
                }
            } else if let (Some(v), true, Some(last)) =
                (ordinal(tok[i].word()), tok.get(i + 1).is_some_and(|t| t.is(&["verse"])), out.last())
            {
                // "chapter 10, we start in the first verse"
                let (b, c, _) = last.at;
                if self.valid(b, c as i64, v) {
                    hit = Some((i + 2, at(b, c as i64, v), false));
                }
            } else if let (Some((b, c)), true, Some(v)) = (ctx, tok[i].is(&VERSE), number_at(i + 1)) {
                let mut k = i + 2;
                while k < n && k < i + 6 && (tok[k].fill() || ordinal(tok[k].word()).is_some()) {
                    k += 1;
                }
                // "verse 25 of 1 Kings ..." is read from the book's name.
                let other = k > i + 2
                    && k < n
                    && tok[i + 2..k].iter().any(|t| t.is(&["of"]))
                    && self.book(&tok, k, false).is_some();
                // "from verse one ... all the way to verse three" is a range.
                let back = &tok[i.saturating_sub(14)..i];
                let range = back.last().is_some_and(|t| t.is(&["to"]))
                    && (back.len() > 1 && back[back.len() - 2].is(&["way"])
                        || back.iter().any(|t| t.is(&VERSE)) && back.iter().any(|t| t.is(&["from"])));
                // Its left side has left the window: it was judged when whole.
                let halved = i < 3 && n > 12;
                if !other && !range && !halved && v != 0 && self.valid(b, c as i64, v) {
                    hit = Some((i + 2, at(b, c as i64, v), false));
                }
            }
            if let Some((end, r, sure)) = hit {
                let cut = tok[end..].iter().all(|t| t.is(&[".", ";", "?", "!"]));
                out.push(Announced { at: r, sure, cut });
                i = end.max(i + 1);
            } else {
                i += 1;
            }
        }
        out
    }

    // ---- Read aloud

    fn pairs(&self, a: Word, b: Word) -> &[(Word, Word, u32)] {
        let from = self.with_pair.partition_point(|p| (p.0, p.1) < (a, b));
        let to = from + self.with_pair[from..].partition_point(|p| (p.0, p.1) == (a, b));
        &self.with_pair[from..to]
    }

    // The ten verses that have the most of these words in them.
    fn candidates(&self, heard: &[Word]) -> Vec<usize> {
        let mut score: HashMap<u32, f64> = HashMap::new();
        for &w in &heard.iter().copied().collect::<BTreeSet<_>>() {
            for &i in self.with_word.get(w as usize).into_iter().flatten() {
                *score.entry(i).or_default() += self.idf(w);
            }
        }
        for (a, b) in heard.windows(2).map(|p| (p[0], p[1])).collect::<BTreeSet<_>>() {
            let with = self.pairs(a, b);
            let telling = 0.6 * (self.verses.len() as f64 / with.len() as f64).ln();
            for &(_, _, i) in with {
                *score.entry(i).or_default() += telling;
            }
        }
        let mut best: Vec<(f64, usize)> = score
            .into_iter()
            .map(|(i, v)| (-v / (12.0 + self.verses[i as usize].len() as f64).sqrt(), i as usize))
            .collect();
        best.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
        best.truncate(10);
        best.into_iter().map(|(_, i)| i).collect()
    }

    // How much of what was heard is in verse i at all.
    fn overlap(&self, heard: &[Word], i: usize) -> f64 {
        let heard: HashSet<Word> = heard.iter().copied().collect();
        let shared: BTreeSet<Word> = self.verses[i].iter().copied().filter(|w| heard.contains(w)).collect();
        shared.into_iter().map(|w| self.idf(w)).sum()
    }

    // The best local alignment of the heard words with verse i.
    fn align(&mut self, heard: &[Word], i: usize) -> Aligned {
        const GAP: f64 = 0.7;
        const MIS: f64 = 1.4;
        #[derive(Clone, Copy, Default)]
        struct Cell {
            score: f64,
            first: usize,
            matched: usize,
            run: usize,
            longest: usize,
            last: usize,
        }
        let verse = std::mem::take(&mut self.verses[i]);
        let mut before = vec![Cell::default(); verse.len() + 1];
        let mut best = Aligned::default();
        for (a, &w) in heard.iter().enumerate() {
            let mut now = vec![Cell::default()];
            for (b, &v) in verse.iter().enumerate() {
                let (d, u, l) = (before[b], before[b + 1], now[b]);
                let z = self.sim(w, v);
                let mut x = if z > 0.0 {
                    let run = if z == 1.0 { d.run + 1 } else { 0 };
                    Cell {
                        score: d.score + z * self.idf(v).max(0.35),
                        first: if d.score > 0.0 { d.first } else { a },
                        matched: d.matched + 1,
                        run,
                        longest: d.longest.max(run),
                        last: a,
                    }
                } else if d.score > MIS {
                    Cell { score: d.score - MIS, run: 0, ..d }
                } else {
                    Cell::default()
                };
                for skipped in [u, l] {
                    if skipped.score - GAP > x.score {
                        x = Cell { score: skipped.score - GAP, run: 0, ..skipped };
                    }
                }
                now.push(x);
                if x.score > best.score {
                    best = Aligned { score: x.score, first: x.first, last: x.last, matched: x.matched, run: x.longest };
                }
            }
            before = now;
        }
        self.verses[i] = verse;
        best
    }
}

// ---- The live loop ----------------------------------------------------------

#[derive(Clone, Debug)]
struct Said {
    word: String,
    key: String,
    // When it was first heard.
    t: f64,
}

// The newest hearing of the last seconds replaces the older ones.
#[derive(Default)]
struct Ear {
    said: Vec<Said>,
    // Where the last window began, and when it came.
    at: usize,
    t: Option<f64>,
}

impl Ear {
    fn hear(&mut self, t: f64, text: &str, span: f64) {
        let since = self.t.map_or(f64::INFINITY, |last| t - last);
        let mut new: Vec<Said> = text
            .split_whitespace()
            .map(|w| {
                let key: String = w
                    .to_lowercase()
                    .chars()
                    .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '\'')
                    .collect();
                Said { word: w.into(), key: stem(&key), t }
            })
            .collect();
        if since > 5.0 {
            self.said.clear();
            self.at = 0;
        }
        if new.is_empty() {
            return;
        }
        // Look for the first words of the new window in the old one: how
        // well they fit, and where. Of equals the earliest new word, then the
        // latest old one.
        let old = &self.said;
        let mut best: Option<(f64, usize, usize)> = None;
        for j in 0..new.len().min(6) {
            for i in self.at..old.len() {
                if old[i].key != new[j].key {
                    continue;
                }
                let fits = |(a, b): (&Said, &Said)| if a.key != b.key { 0 } else { 1 + (a.key.len() > 3) as u32 };
                let n: u32 = old[i..].iter().zip(&new[j..]).take(4).map(fits).sum();
                let off = (i as f64 - self.at as f64 - 2.0 - j as f64).abs();
                let fit = n as f64 - 0.5 * j as f64 - 0.1 * off;
                if fit >= 1.0 && best.is_none_or(|(most, bj, _)| fit > most || fit == most && j == bj) {
                    best = Some((fit, j, i));
                }
            }
        }
        let (i, j) = match best {
            Some((_, j, i)) => (i, j),
            None => (if since < 3.0 { self.at } else { self.said.len() }, 0),
        };
        for (a, b) in self.said[i..].iter().zip(&mut new[j..]) {
            b.t = a.t;
        }
        self.said.truncate(i);
        self.said.extend(new.drain(j..));
        self.at = i.saturating_sub(j);
        self.t = Some(t);
        let gone = self.said.iter().position(|x| x.t > t - span).unwrap_or(self.said.len());
        self.said.drain(..gone);
        self.at = self.at.saturating_sub(gone);
    }

    fn text(&self, t: f64, span: f64) -> String {
        self.said.iter().filter(|x| x.t > t - span).map(|x| x.word.as_str()).collect::<Vec<_>>().join(" ")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Mention {
    Whole(Ref),
    // Without its book.
    Verse(u32),
    Chapter(u32),
}

// A verse that may be the one read, and how well what was heard fits it.
#[derive(Clone, Copy)]
struct Reading {
    total: f64,
    verse: usize,
    fit: Aligned,
}

impl Reading {
    // Both explain the same words.
    fn shares(&self, r: &Reading) -> bool {
        let both = self.fit.last.min(r.fit.last) as f64 - self.fit.first.max(r.fit.first) as f64;
        both > 0.5 * (r.fit.last - r.fit.first) as f64
    }
}

pub struct Follower {
    pub bible: Bible,
    p: Settings,
    ear: Ear,
    // The chapter open, and since when.
    ctx: Option<((usize, u32), f64)>,
    // The verse now shown, when it was last heard, and when it was begun.
    cur: Option<Ref>,
    tcur: f64,
    since: f64,
    said: HashMap<Mention, f64>,
    held: HashSet<Ref>,
    last: Vec<Word>,
    // When each verse was last shown.
    done: HashMap<usize, f64>,
}

impl Follower {
    pub fn new(bible: Bible, p: Settings) -> Self {
        Follower {
            bible,
            p,
            ear: Ear::default(),
            ctx: None,
            cur: None,
            tcur: f64::NEG_INFINITY,
            since: f64::NEG_INFINITY,
            said: HashMap::new(),
            held: HashSet::new(),
            last: vec![],
            done: HashMap::new(),
        }
    }

    // The verse now shown, for as long as the next one is waited for.
    pub fn current(&self, t: f64) -> Option<Ref> {
        self.cur.filter(|_| t - self.tcur < self.p.follow)
    }

    fn open(&mut self, t: f64, r: Ref) {
        self.ctx = Some(((r.0, r.1), t));
    }

    // One window of heard text (the last 6 s, once a second). Tells which verse
    // to show, once per change. `gate`: people are singing, so it is no reading.
    pub fn update(&mut self, t: f64, text: &str, gate: bool) -> Vec<Event> {
        if gate {
            self.ear = Ear::default();
            return vec![];
        }
        let p = self.p.clone();
        let mut events = vec![];
        self.ctx = self.ctx.filter(|(_, then)| t - then <= p.keep);

        // Announced?
        self.ear.hear(t, text, p.span);
        let held = std::mem::take(&mut self.held);
        for a in self.bible.refs(&self.ear.text(t, p.look), self.ctx.map(|c| c.0)) {
            let r = a.at;
            if a.cut && !held.contains(&r) {
                self.held.insert(r); // "chapter twenty" may become twenty-one
                continue;
            }
            let ago = |last: Option<f64>| last.map_or(f64::INFINITY, |last| t - last);
            if !a.sure {
                // "verse 34" belongs to the book open when it was said.
                let alone = if r.2 > 0 { Mention::Verse(r.2) } else { Mention::Chapter(r.1) };
                if ago(self.said.insert(alone, t)) < 12.0 {
                    continue;
                }
            }
            if ago(self.said.insert(Mention::Whole(r), t)) > 25.0 {
                if r.2 != 0 || self.ctx.map(|c| c.0) != Some((r.0, r.1)) {
                    let kind = if r.2 > 0 { Kind::Verse } else { Kind::Chapter };
                    events.push(Event { kind, at: r, score: if a.sure { 1.0 } else { 0.5 } });
                    if r.2 > 0 {
                        self.cur = Some(r);
                        (self.tcur, self.since) = (t, t);
                        self.done.insert(self.bible.at[&r], t);
                    }
                }
                self.open(t, r);
            }
        }

        // Read aloud?
        let (mut heard, mut times) = (vec![], vec![]);
        for x in &self.ear.said {
            for w in words(&spoken(&x.word)) {
                heard.push(self.bible.id(stem(&w)));
                times.push(x.t);
            }
        }
        if heard.len() < 4 || heard == self.last {
            return events;
        }
        self.last = heard.clone();
        // Other verses are judged only by words said since the verse now shown
        // was begun, that verse by all of them.
        let k = times.iter().position(|&then| then >= self.since).unwrap_or(times.len());
        let shown = self.cur.map(|r| self.bible.at[&r]);
        let mut near: BTreeSet<usize> = BTreeSet::new();
        if let Some(((b, c), _)) = self.ctx {
            near.extend((1..=self.bible.nv[&(b, c)]).map(|v| self.bible.at[&(b, c, v)]));
        }
        let mut next: BTreeSet<usize> = BTreeSet::new();
        if let (Some(ic), Some(cur)) = (shown, self.cur.filter(|_| t - self.tcur < p.follow)) {
            let same_book = |x: &usize| self.bible.refs.get(*x).is_some_and(|r| r.0 == cur.0);
            next.extend([ic + 1, ic + 2].into_iter().filter(same_book));
            near.extend(&next);
        }
        let mut all = near.clone();
        all.extend(self.bible.candidates(&heard[k..]));
        all.extend(shown);
        let mut readings: Vec<Reading> = vec![];
        for i in all {
            let from = if Some(i) == shown { 0 } else { k };
            let is_near = near.contains(&i);
            if self.bible.overlap(&heard[from..], i) < if is_near { 6.0 } else { p.open * 0.6 } {
                continue;
            }
            let mut fit = self.bible.align(&heard[from..], i);
            fit.first += from;
            fit.last += from;
            readings.push(Reading { total: fit.score + if is_near { p.ctxbonus } else { 0.0 }, verse: i, fit });
        }
        readings.sort_by(|a, b| {
            b.total.partial_cmp(&a.total).unwrap_or(Ordering::Equal).then(b.verse.cmp(&a.verse))
        });
        let others = readings.iter().filter(|q| Some(q.verse) != shown).take(4);
        let after = readings.iter().skip(4).filter(|q| next.contains(&q.verse));
        let mut old: Vec<Reading> = vec![];
        for r in others.chain(after) {
            let (i, at) = (r.verse, self.bible.refs[r.verse]);
            let (is_near, is_next) = (near.contains(&i), next.contains(&i));
            let back = self.cur.is_some_and(|c| (c.0, c.1) == (at.0, at.1)) && shown.is_some_and(|ic| i < ic);
            let need = if is_next && shown.is_some_and(|ic| i == ic + 1) {
                p.next
            } else if !is_near || back {
                p.open // going back takes full proof
            } else {
                p.chap
            };
            if r.fit.score < need
                || r.fit.matched < if is_near { p.cwords } else { p.words }
                || r.fit.run < if is_near { 2 } else { p.run }
            {
                continue;
            }
            // Another verse explains the same words as well: wait. For the next
            // verse only the one now shown counts (1 Kings 11:3 and 11:4 share
            // a line).
            let rival = |q: &Reading| {
                q.verse != i
                    && q.shares(r)
                    && if is_next {
                        Some(q.verse) == shown && q.fit.score > r.fit.score - p.margin
                    } else {
                        q.total > r.total - p.margin && !next.contains(&q.verse)
                    }
            };
            if readings.iter().any(rival) {
                continue;
            }
            if self.done.get(&i).is_some_and(|then| t - then < 25.0) || old.iter().any(|q| q.shares(r)) {
                old.push(*r); // shown a moment ago, and so explained
                continue;
            }
            self.done.insert(i, t);
            events.push(Event { kind: Kind::Read, at, score: (r.fit.score * 10.0).round() / 10.0 });
            self.cur = Some(at);
            (self.tcur, self.since) = (t, times[r.fit.first]);
            self.open(t, at);
            return events;
        }
        // Still being read?
        let still = readings.iter().find(|q| Some(q.verse) == shown && q.fit.score >= p.chap);
        if let (Some(q), Some(cur)) = (still, self.cur) {
            self.open(t, cur);
            if heard.len() - q.fit.last <= 3 {
                self.tcur = t;
            }
        }
        events
    }
}

#[cfg(test)]
#[path = "verses_tests.rs"]
pub mod tests;
