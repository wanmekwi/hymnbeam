// whisper.cpp's matrix multiplication, where nearly all the time goes, for two
// kinds of Intel and AMD processors in one build. whisper.cmake compiles
// whisper.cpp's own sgemm.cpp as it is for those with AVX, under another name,
// and this file in its place. This file is compiled for AVX2 and FMA, holds
// sgemm.cpp a second time, and is entered only where the processor has both
// (see `Whisper::open` in listener.rs, which decides).
//
// That is safe because everything in sgemm.cpp but its one function is private
// to the file: nothing compiled for AVX2 here can be mistaken by the linker for
// its AVX twin. The choice itself must not run AVX2 either, so it is made in
// sgemm-choose.c.
#define llamafile_sgemm hymnbeam_sgemm_avx2
#include "llamafile/sgemm.cpp"
