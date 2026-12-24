# Listening engine: experiment

Turns the last 6 s of microphone sound into rough text with whisper.cpp (through `whisper-rs`).
Standalone crate; the app does not use it.

- `src/lib.rs`: `Listener` (`open`, `feed` 16 kHz mono samples, `hear`)
- `src/bin/bench.rs`: speed, peak memory, and the text heard in each window
- `score.py`: that text against the large model's words

```
cargo build --release
target/release/bench $FOLLOW_DATA/wav/mar.wav <model.bin> <out.tsv>   # win, hop, ctx, threads, ...
python3 score.py 6 <out.tsv>
```

To build: Rust, CMake, a C++ compiler and libclang. CPU choices are in `.cargo/config.toml`.
Models, recordings and output stay outside the repo; `out.tsv` holds a transcript.

Model: FUTO's `base.en` (Apache-2.0), fine-tuned so the encoder can be shortened (`audio_ctx`) without the
decoder looping: https://github.com/futo-org/whisper-acft
