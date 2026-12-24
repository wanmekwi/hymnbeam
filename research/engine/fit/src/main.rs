//! fit <model.bin> [threads=2] [audio_ctx=384] [batch=128]
//! Reads requests from standard input, one a line:   wav<TAB>end time<TAB>text<TAB>text...
//! (the 6 s before the end time; 16 kHz mono; time -1 = silence). Answers one line for each text:
//! bytes of each token, comma-separated<TAB>log-probability of each token.
//! The sound is encoded again only when the file or time changes. Timings go to standard error at the end.
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::fs::File;
use std::io::{stdin, stdout, BufRead, Read, Seek, SeekFrom, Write};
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
    let int = |i: usize, d: i32| a.get(i).map_or(d, |v| v.parse().unwrap());
    let (threads, audio_ctx, batch) = (int(1, 2), int(2, 384), int(3, 128));
    let model = CString::new(a.first().expect("see the top of main.rs").as_str()).unwrap();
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
    let (mut files, mut last) = (HashMap::new(), String::new());
    let (mut encode, mut score, mut pieces) = (vec![], vec![], 0);
    for l in stdin().lock().lines() {
        let l = l.unwrap();
        let p: Vec<&str> = l.split('\t').collect();
        let at = format!("{}\t{}", p[0], p[1]);
        if at != last {
            let x = window(&mut files, p[0], p[1].parse().unwrap());
            let t0 = Instant::now();
            let r = unsafe { whisper_fit_encode(ctx, state, x.as_ptr(), x.len() as i32, audio_ctx, threads) };
            assert_eq!(r, 0);
            encode.push(t0.elapsed().as_secs_f64() * 1e3);
            last = at;
        }
        let (mut tokens, mut lens) = (vec![], vec![]);
        for text in &p[2..] {
            let text = CString::new(format!(" {text}")).unwrap();
            let mut t = vec![0; 400];
            let n = unsafe { whisper_tokenize(ctx, text.as_ptr(), t.as_mut_ptr(), 400) };
            assert!(n > 0, "a text is empty or too long");
            tokens.extend_from_slice(&t[..n as usize]);
            lens.push(n);
        }
        let mut lp = vec![0f32; tokens.len()];
        let t0 = Instant::now();
        let r = unsafe {
            whisper_fit_score(ctx, state, tokens.as_ptr(), lens.as_ptr(), lens.len() as i32, batch, threads, lp.as_mut_ptr())
        };
        assert_eq!(r, 0);
        score.push(t0.elapsed().as_secs_f64() * 1e3);
        pieces += lens.len();
        let mut out = stdout().lock();
        let mut i = 0;
        for n in lens {
            let r = i..i + n as usize;
            let bytes = |&x: &i32| unsafe { CStr::from_ptr(whisper_token_to_str(ctx, x)) }.to_bytes().len().to_string();
            let b: Vec<String> = tokens[r.clone()].iter().map(bytes).collect();
            let v: Vec<String> = lp[r.clone()].iter().map(|v| format!("{v:.3}")).collect();
            writeln!(out, "{}\t{}", b.join(","), v.join(",")).unwrap();
            i = r.end;
        }
        out.flush().unwrap();
    }
    if score.is_empty() {
        return;
    }
    let total: f64 = score.iter().sum();
    let q = |v: &mut Vec<f64>, p: f64| {
        v.sort_by(f64::total_cmp);
        v[((v.len() - 1) as f64 * p) as usize]
    };
    eprintln!(
        "{} windows, encode median {:.0} p95 {:.0} ms | {} requests, median {:.0} p95 {:.0} ms, {:.1} ms a piece",
        encode.len(), q(&mut encode, 0.5), q(&mut encode, 0.95), score.len(), q(&mut score, 0.5), q(&mut score, 0.95),
        total / pieces as f64
    );
}
