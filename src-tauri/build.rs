fn main() {
    // Without .cargo/config.toml, whisper.cpp is built for this very computer's
    // CPU, and the app would crash on others.
    println!("cargo:rerun-if-env-changed=GGML_NATIVE");
    let follow = std::env::var_os("CARGO_FEATURE_FOLLOW").is_some();
    if follow && std::env::var("GGML_NATIVE").as_deref() != Ok("OFF") {
        panic!("To build with the feature `follow`, run cargo from the src-tauri folder");
    }
    tauri_build::build()
}
