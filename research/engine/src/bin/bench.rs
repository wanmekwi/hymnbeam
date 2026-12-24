//! bench <wav> <model.bin> <out.tsv> [win=6] [hop=5] [ctx=384] [threads=2] [flash=1]
//!       [n=0 (limit)] [ranges=1030-1189,1400-2262] [prompts=<file: start<TAB>end<TAB>text>]
//! Writes "end-time, ms, cpu-ms, confidence, tokens, text" per window and prints timing and peak memory.
use hymnbeam_engine::{Listener, Settings, RATE};
use std::io::{Read, Seek, SeekFrom, Write};
use std::{collections::HashMap, fs::File, path::Path, time::Instant};

/// Reads part of a plain 44-byte-header, 16 kHz, mono, 16-bit WAV.
fn slice(f: &mut File, from: f64, to: f64) -> Vec<f32> {
    let a = (from * RATE as f64) as u64;
    let n = ((to - from) * RATE as f64) as usize;
    let mut b = vec![0u8; n * 2];
    f.seek(SeekFrom::Start(44 + a * 2)).unwrap();
    f.read_exact(&mut b).unwrap();
    b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect()
}

#[cfg(unix)]
fn cpu_ms_and_peak_mb() -> (f64, f64) {
    let mut u: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
    let ms = |t: libc::timeval| t.tv_sec as f64 * 1e3 + t.tv_usec as f64 / 1e3;
    let unit = if cfg!(target_os = "macos") { 1024.0 * 1024.0 } else { 1024.0 };
    (ms(u.ru_utime) + ms(u.ru_stime), u.ru_maxrss as f64 / unit)
}
#[cfg(not(unix))]
fn cpu_ms_and_peak_mb() -> (f64, f64) {
    (0.0, 0.0)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    assert!(a.len() >= 3, "bench <wav> <model.bin> <out.tsv> [key=value ...]");
    let kv: HashMap<&str, &str> = a[3..].iter().filter_map(|s| s.split_once('=')).collect();
    let num = |k: &str, d: f64| kv.get(k).map_or(d, |v| v.parse().unwrap());
    let (win, hop) = (num("win", 6.0), num("hop", 5.0));
    let limit = num("n", 0.0) as usize;
    let prompts: Vec<(f64, f64, String)> = kv.get("prompts").map_or(vec![], |f| {
        std::fs::read_to_string(f).unwrap().lines().map(|l| {
            let p: Vec<&str> = l.splitn(3, '\t').collect();
            (p[0].parse().unwrap(), p[1].parse().unwrap(), p[2].to_string())
        }).collect()
    });
    let mut ends = vec![];
    for r in kv.get("ranges").unwrap_or(&"1030-1189,1400-2262").split(',') {
        let (s, e) = r.split_once('-').unwrap();
        let mut t = s.parse::<f64>().unwrap() + win;
        let e: f64 = e.parse().unwrap();
        while t <= e {
            ends.push(t);
            t += hop;
        }
    }
    if limit > 0 && ends.len() > limit {
        ends = (0..limit).map(|i| ends[i * ends.len() / limit]).collect(); // spread evenly
    }
    let settings = Settings {
        window_s: win as f32,
        audio_ctx: num("ctx", 384.0) as i32,
        threads: num("threads", 2.0) as i32,
        flash_attn: num("flash", 1.0) != 0.0,
    };
    let mut wav = File::open(&a[0]).unwrap();
    let t0 = Instant::now();
    let mut l = Listener::open(Path::new(&a[1]), settings).unwrap();
    let load = t0.elapsed().as_millis();
    let mut out = File::create(&a[2]).unwrap();
    l.feed(&slice(&mut wav, ends[0] - win, ends[0]));
    l.hear().unwrap(); // warm-up, not counted
    let (mut wall, mut cpu, mut toks) = (vec![], vec![], 0);
    for &t in &ends {
        l.feed(&slice(&mut wav, t - win, t));
        let prompt = prompts.iter().find(|p| t > p.0 && t <= p.1).map_or("", |p| &p.2);
        let (c0, s) = (cpu_ms_and_peak_mb().0, Instant::now());
        let h = l.hear_with_prompt(prompt).unwrap();
        let (ms, c) = (s.elapsed().as_secs_f64() * 1e3, cpu_ms_and_peak_mb().0 - c0);
        wall.push(ms);
        cpu.push(c);
        toks += h.tokens;
        writeln!(out, "{t:.1}\t{ms:.0}\t{c:.0}\t{:.3}\t{}\t{}", h.confidence, h.tokens, h.text).unwrap();
    }
    let q = |v: &mut Vec<f64>, p: f64| {
        v.sort_by(f64::total_cmp);
        v[((v.len() - 1) as f64 * p).round() as usize]
    };
    println!(
        "n={} load={load}ms median={:.0} p95={:.0} max={:.0} cpu_median={:.0} tok/pass={:.1} peakMB={:.0}",
        ends.len(), q(&mut wall, 0.5), q(&mut wall, 0.95), q(&mut wall, 1.0), q(&mut cpu, 0.5),
        toks as f64 / ends.len() as f64, cpu_ms_and_peak_mb().1
    );
}
