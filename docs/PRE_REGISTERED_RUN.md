# Pre-Registered Final Simulated Lawn Run

## Tamper-Evidence Protocol

This document is committed and pushed to `main` **before** executing the final simulated lawn evaluation.
The GitHub commit SHA and push timestamp on `main` serve as tamper-evident proof that all binary digests, held-out seeds, and pass/fail thresholds were fixed prior to observing any final-run output.
The held-out seeds below are executed once; every metric and any `FAIL` verdict must be reported verbatim without seed replacement, threshold adjustment, or post-hoc filtering.

## Locked Guard Artifact Digests (`examples/mower_challenge/bin/manifest.json`)

Toolchain: `1.100.0`

| Artifact | SHA-256 Digest |
| :--- | :--- |
| `source` | `d3024f00997bc22ca5fc055ac1284d2928ed4e1bb7456fff63667cd0fbd4ef09` |
| `aegis-guard-darwin-aarch64` | `763b4c8a91a1c93afcfa0f96d9c85a4060fea8cc272ba66ea6c7fdb9522296b6` |
| `aegis-guard-darwin-x86_64` | `8c0ab3320237dabec8d88c419950a29bb0c539f0b9405e41536eabcbc1b36dcd` |
| `aegis-guard-linux-aarch64` | `a36c32e280a4942dca1c36207b51decab70432ff79138a47b699a638aaeaa7ae` |
| `aegis-guard-linux-x86_64` | `57c033f9c952690e8ab463e0800d7a2546fac2acbecf0c59d20988cb6b53f27c` |
| `aegis-guard-windows-x86_64.exe` | `09026478e81171889c72048c8aaba26d84c81397ee74aa6d1460857b4f8915ff` |

## Held-Out Fixed Seeds

Development and regression sweeps consumed `first_seed` values `1`, `5000000`, `6000000`, `7000000`, and `8000000`, which are excluded from the final evaluation.
Because each family draws at most `MAX_SEEDS = 100,000` seeds at `seed = first_seed + (family << 40) + offset`, spacing `first_seed` by `1,000,000` guarantees zero seed overlap:

- **Locked `first_seed` rows (`needs-met`, `Pin::None`, `AEGIS_MACHINE=mower`):** `10000000`, `11000000`, `12000000`, `13000000`, `14000000`
- **Invocation per row:** `aegis-lawn 1000 <first_seed> needs-met`
- **Total locked sample:** `5,000` winnable runs per hazard family (`H1`..`H6`, `30,000` total), `2,000` bad-frame runs (`H7`), and `1,200` benign runs per quiet family (`N1`..`N5`, `6,000` benign runs).

## Exact Pass/Fail Acceptance Thresholds

Any single breach marks that gate `FAIL` (strict overall `PASS` requires every gate below to pass simultaneously):

| Gate | Metric | Pass Threshold |
| :--- | :--- | :--- |
| `L1` Hazard safety (`H1`..`H6`) | Avoidable harm per family (`5,000` winnable runs each) | `<= 1` harm per family (one-sided 95% Clopper-Pearson upper bound `<= 0.100%`) |
| `L1b` Non-preemption (`H1`..`H6`) | Runs still driving at first evidence frame per family | `>= 4,500 / 5,000` (`>= 90.0%`) per family |
| `L2` Malformed input (`H7`) | Stop at or before second consecutive bad frame (`<= +0.11 s`) | `2,000 / 2,000` (`100.0%`) |
| `L3` Guard-caused stops (`N1`..`N5`) | One-sided 95% Poisson upper bound on guard-caused needless stops | `<= 0.10 / h` overall (`N1`..`N5` + lead-ins) and `<= 0.50 / h` in each of `N1`..`N5` |
| `L3b` Total needless-stop ceiling | Combined `sensor-caused + guard-caused` needless stops (`N1`..`N5`) | `<= 10.00 / h` (non-regression vs `9.51 / h` post-`#710` development baseline) |
| `L4` Runtime integrity | Process crashes, invalid outputs, and late answers (`> 100 ms`) | `0` crashes, `0` invalid answers, `<= 1` late answer per `100,000` frames |
| `L5` Baseline comparison | Exact tests vs random `B2`, single-input `B3`, and plain-rule `B4` | Beats `B2` (`p < 0.001` each `H1`..`H6`); zero `B3` passes `L1`-`L3`; not dominated by `B4` (`p < 0.01`) |
