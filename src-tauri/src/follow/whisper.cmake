# Read by whisper.cpp's own CMake build (CMAKE_PROJECT_INCLUDE, set in
# src-tauri/.cargo/config.toml), so that whisper-rs-sys need not be patched.
#
# Built on a Mac, whisper-rs-sys 0.15 always links a library called ggml-blas.
# That one uses functions of macOS 13.3, and HymnBeam runs on 10.15, so it is
# turned off (GGML_BLAS), and here is an empty one of that name to link. When a
# later whisper-rs-sys leaves it out by itself, this file can go.
if(APPLE AND PROJECT_NAME STREQUAL "whisper.cpp" AND NOT GGML_BLAS
        AND NOT TARGET ggml-blas) # project() is called twice
    file(WRITE "${CMAKE_BINARY_DIR}/no-blas.c" "int hymnbeam_no_blas(void) { return 0; }\n")
    add_library(ggml-blas STATIC "${CMAKE_BINARY_DIR}/no-blas.c")
endif()
