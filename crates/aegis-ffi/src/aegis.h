#ifndef AEGIS_H
#define AEGIS_H

#include <stddef.h>
#include <stdint.h>

typedef int32_t AegisStatus;

/* Stable return codes. See aegis_shield_step for the output contract. */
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

typedef struct ShieldInput {
    _Alignas(8) double state[4];
    double nominal[4];
    double lower[4];
    double upper[4];
    double braking[4];
    uint32_t phase_one_budget;
    uint32_t iteration_budget;
} ShieldInput;

_Static_assert(sizeof(ShieldInput) == 168, "ShieldInput size");
_Static_assert(_Alignof(ShieldInput) == 8, "ShieldInput alignment");

#define AEGIS_SHIELD_MAX_BUDGET UINT32_C(1024)

/*
 * Pass exact byte sizes: sizeof(ShieldWorkspace), sizeof(ShieldInput), and
 * 4 * sizeof(double). Inputs must be initialized, readable, unmodified, and
 * 8-byte aligned. Output must be exclusively writable and double-aligned.
 * All three regions must be disjoint and valid for the duration of the call.
 *
 * Supply up to eight active rows A u <= b for the supplied state. Eight
 * additional rows enforce actuator bounds. All stored coefficients must be
 * finite. The cost is 0.5 (u - nominal)^T H (u - nominal) + c^T u.
 * Each budget may range from zero to AEGIS_SHIELD_MAX_BUDGET.
 *
 * INVALID_INPUT leaves output untouched. OPTIMAL writes the checked control.
 * FALLBACK, INFEASIBLE, and EXHAUSTED write the configured braking control.
 */
AegisStatus aegis_shield_step(const ShieldWorkspace *workspace, size_t workspace_bytes,
                             const ShieldInput *input, size_t input_bytes,
                             double *output, size_t output_bytes);

#endif /* AEGIS_H */
