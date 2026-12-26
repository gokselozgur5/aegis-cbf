#ifndef AEGIS_H
#define AEGIS_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
#define AEGIS_ALIGNAS alignas
#define AEGIS_ALIGNOF alignof
#define AEGIS_STATIC_ASSERT static_assert
#else
#define AEGIS_ALIGNAS _Alignas
#define AEGIS_ALIGNOF _Alignof
#define AEGIS_STATIC_ASSERT _Static_assert
#endif

typedef int32_t AegisStatus;

/* Stable return codes. See aegis_shield_step for the output contract. */
#define AEGIS_STATUS_OPTIMAL INT32_C(0)
#define AEGIS_STATUS_FALLBACK INT32_C(1)
#define AEGIS_STATUS_INVALID_INPUT INT32_C(2)
#define AEGIS_STATUS_INFEASIBLE INT32_C(3)
#define AEGIS_STATUS_EXHAUSTED INT32_C(4)

/* Fixed state and control dimensions and maximum caller rows. Actuator bounds are separate. */
#define AEGIS_SHIELD_MAX_STATES 4
#define AEGIS_SHIELD_MAX_CONTROLS 4
#define AEGIS_SHIELD_MAX_ROWS 8

/* Row-major QP storage with native byte order and binary64 coefficients. */
typedef struct ShieldWorkspace {
    AEGIS_ALIGNAS(8) double h[AEGIS_SHIELD_MAX_CONTROLS][AEGIS_SHIELD_MAX_CONTROLS];
    double c[AEGIS_SHIELD_MAX_CONTROLS];
    double a[16][AEGIS_SHIELD_MAX_CONTROLS];
    double b[16];
    uint64_t active_rows;
} ShieldWorkspace;

AEGIS_STATIC_ASSERT(sizeof(ShieldWorkspace) == 808, "ShieldWorkspace size");
AEGIS_STATIC_ASSERT(AEGIS_ALIGNOF(ShieldWorkspace) == 8, "ShieldWorkspace alignment");

typedef struct ShieldInput {
    AEGIS_ALIGNAS(8) double state[AEGIS_SHIELD_MAX_STATES];
    double nominal[AEGIS_SHIELD_MAX_CONTROLS];
    double lower[AEGIS_SHIELD_MAX_CONTROLS];
    double upper[AEGIS_SHIELD_MAX_CONTROLS];
    double braking[AEGIS_SHIELD_MAX_CONTROLS];
    uint32_t phase_one_budget;
    uint32_t iteration_budget;
} ShieldInput;

AEGIS_STATIC_ASSERT(sizeof(ShieldInput) == 168, "ShieldInput size");
AEGIS_STATIC_ASSERT(AEGIS_ALIGNOF(ShieldInput) == 8, "ShieldInput alignment");

#undef AEGIS_ALIGNAS
#undef AEGIS_ALIGNOF
#undef AEGIS_STATIC_ASSERT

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
 * To reuse a workspace for an independent case, zero exactly
 * sizeof(ShieldWorkspace) bytes while no call is reading it, for example
 * memset(workspace, 0, sizeof(ShieldWorkspace)) from <string.h>, then write
 * the new coefficients. The workspace holds only h, c, a, b and active_rows.
 * Each step builds its filter anew, so no multipliers, diagnostics or input
 * history persist between calls.
 *
 * INVALID_INPUT leaves output untouched. OPTIMAL writes the checked control.
 * FALLBACK, INFEASIBLE, and EXHAUSTED write the configured braking control.
 */
#ifdef __cplusplus
extern "C"
#endif
AegisStatus aegis_shield_step(const ShieldWorkspace *workspace, size_t workspace_bytes,
                             const ShieldInput *input, size_t input_bytes,
                             double *output, size_t output_bytes);

#endif /* AEGIS_H */
