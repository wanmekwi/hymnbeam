// One name, two matrix multiplications: see sgemm-avx2.cpp.
struct ggml_compute_params;
#include "llamafile/sgemm.h"

int hymnbeam_avx2 = 0;

#define ARGUMENTS const struct ggml_compute_params * params, int64_t m, int64_t n, int64_t k, \
    const void * a, int64_t lda, const void * b, int64_t ldb, void * c, int64_t ldc, int at, int bt, int ct

bool hymnbeam_sgemm_avx(ARGUMENTS);
bool hymnbeam_sgemm_avx2(ARGUMENTS);

bool llamafile_sgemm(ARGUMENTS) {
    return (hymnbeam_avx2 ? hymnbeam_sgemm_avx2 : hymnbeam_sgemm_avx)(params, m, n, k, a, lda, b, ldb, c, ldc, at, bt, ct);
}
