//! fit <model.bin> <audio_ctx> <threads> <batch> <pieces.tsv> <windows.tsv> <out.f32> <tokens.tsv>
//! pieces:  song<TAB>text        windows: wav<TAB>end time<TAB>song[,song]   (6 s, 16 kHz mono; time -1 = silence)
//! out:     log-probability of every token of every piece of the song(s), window after window (little-endian f32)
//! tokens:  song<TAB>length in bytes of each token, one line per piece
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::fs::{read_to_string, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::time::Instant;
use whisper_rs_sys::*;

const RATE: f64 = 16_000.0;
const WIN: f64 = 6.0;

unsafe extern "C" fn quiet(_: ggml_log_level, _: *const c_char, _: *mut c_void) {}

/// The window that ends at `t`, brought to the same peak level. Expects a 44-byte WAV header.
fn window(files: &mut HashMap<String, File>, wav: &str, t: f64) -> Vec<f32> {
    let n = (WIN * RATE) as usize;
    if t < 0.0 {
        return vec![0.0; n];
    }
    let f = files.entry(wav.into()).or_insert_with(|| File::open(wav).unwrap());
    let mut b = vec![0u8; 2 * n];
    f.seek(SeekFrom::Start(44 + 2 * ((t - WIN) * RATE) as u64)).unwrap();
    f.read_exact(&mut b).unwrap();
    let mut x: Vec<f32> =
        b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
    let peak = x.iter().fold(1e-4f32, |m, v| m.max(v.abs()));
    x.iter_mut().for_each(|v| *v *= 0.9 / peak);
    x
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    assert!(a.len() == 8, "see the top of main.rs");
    let int = |i: usize| a[i].parse::<i32>().unwrap();
    let (audio_ctx, threads, batch) = (int(1), int(2), int(3));
    let model = CString::new(a[0].clone()).unwrap();
    // SAFETY: the context and state live until the process ends; every buffer handed over outlives its call.
    let (ctx, state) = unsafe {
        whisper_log_set(Some(quiet), std::ptr::null_mut());
        let mut p = whisper_context_default_params();
        p.use_gpu = false;
        p.flash_attn = true;
        let ctx = whisper_init_from_file_with_params_no_state(model.as_ptr(), p);
        assert!(!ctx.is_null(), "cannot open the model");
        (ctx, whisper_init_state(ctx))
    };

    let mut songs: HashMap<String, (Vec<i32>, Vec<i32>)> = HashMap::new(); // tokens, tokens per piece
    let mut out = BufWriter::new(File::create(&a[7]).unwrap());
    for l in read_to_string(&a[4]).unwrap().lines() {
        let (song, text) = l.split_once('\t').unwrap();
        let text = CString::new(format!(" {text}")).unwrap();
        let mut t = vec![0; 400];
        let n = unsafe { whisper_tokenize(ctx, text.as_ptr(), t.as_mut_ptr(), 400) };
        assert!(n > 0, "a piece is empty or too long");
        t.truncate(n as usize);
        let bytes = |&x: &i32| unsafe { CStr::from_ptr(whisper_token_to_str(ctx, x)) }.to_bytes().len();
        let lens: Vec<String> = t.iter().map(|x| bytes(x).to_string()).collect();
        writeln!(out, "{song}\t{}", lens.join(" ")).unwrap();
        let e = songs.entry(song.into()).or_default();
        e.0.extend(t);
        e.1.push(n);
    }
    out.flush().unwrap();

    let mut out = BufWriter::new(File::create(&a[6]).unwrap());
    let (mut files, mut encode, mut score, mut tokens) = (HashMap::new(), vec![], vec![], 0);
    for l in read_to_string(&a[5]).unwrap().lines() {
        let p: Vec<&str> = l.split('\t').collect();
        let x = window(&mut files, p[0], p[1].parse().unwrap());
        let t0 = Instant::now();
        let r = unsafe { whisper_fit_encode(ctx, state, x.as_ptr(), x.len() as i32, audio_ctx, threads) };
        assert_eq!(r, 0);
        encode.push(t0.elapsed().as_secs_f64() * 1e3);
        for s in p[2].split(',') {
            let (t, n) = &songs[s];
            let mut lp = vec![0f32; t.len()];
            let t0 = Instant::now();
            let r = unsafe {
                whisper_fit_score(ctx, state, t.as_ptr(), n.as_ptr(), n.len() as i32, batch, threads, lp.as_mut_ptr())
            };
            assert_eq!(r, 0);
            score.push(t0.elapsed().as_secs_f64() * 1e3);
            tokens += t.len();
            lp.iter().for_each(|v| out.write_all(&v.to_le_bytes()).unwrap());
        }
    }
    out.flush().unwrap();
    let total: f64 = score.iter().sum();
    let q = |v: &mut Vec<f64>, p: f64| {
        v.sort_by(f64::total_cmp);
        v[((v.len() - 1) as f64 * p) as usize]
    };
    println!(
        "windows {} | encode median {:.0} p95 {:.0} ms | score median {:.0} p95 {:.0} ms, {:.2} ms a token",
        encode.len(), q(&mut encode, 0.5), q(&mut encode, 0.95), q(&mut score, 0.5), q(&mut score, 0.95),
        total / tokens as f64
    );
}
