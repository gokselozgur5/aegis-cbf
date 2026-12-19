#ifndef AEGIS_H
#define AEGIS_H

#include <stdint.h>

typedef int32_t AegisStatus;

/* Stable values. Every status except OPTIMAL indicates braking was selected. */
#define AEGIS_STATUS_OPTIMAL INT32_C(0)
#define AEGIS_STATUS_FALLBACK INT32_C(1)
#define AEGIS_STATUS_INVALID_INPUT INT32_C(2)
#define AEGIS_STATUS_INFEASIBLE INT32_C(3)
#define AEGIS_STATUS_EXHAUSTED INT32_C(4)

/* Row-major QP storage with native byte order and binary64 coefficients. */
typedef struct ShieldWorkspace {
    _Alignas(8) double h[4][4];
    double c[4];
    double a[16][4];
    double b[16];
    uint64_t active_rows;
} ShieldWorkspace;

_Static_assert(sizeof(ShieldWorkspace) == 808, "ShieldWorkspace size");
_Static_assert(_Alignof(ShieldWorkspace) == 8, "ShieldWorkspace alignment");

#endif /* AEGIS_H */
