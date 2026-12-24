fn main() {
    // Without .cargo/config.toml, whisper.cpp is built for this very computer's
    // CPU, and the app would crash on others.
    println!("cargo:rerun-if-env-changed=GGML_NATIVE");
    let follow = std::env::var_os("CARGO_FEATURE_FOLLOW").is_some();
    if follow && std::env::var("GGML_NATIVE").as_deref() != Ok("OFF") {
        panic!("To build with the feature `follow`, run cargo from the src-tauri folder");
    }
    // cpal can also record what a Mac plays, with functions of macOS 14.2. We
    // never ask it to, but on an older Mac the app might not even open for want
    // of them. Linked weakly, they may be missing.
    if follow && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-weak_framework,CoreAudio");
    }
    tauri_build::build()
}
