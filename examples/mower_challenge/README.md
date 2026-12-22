# Offline mower safety challenge

The demo models a mower request, a synthetic person entering its path, a delayed alert, and an operator approving without reviewing.

The read-only mock Device app exposes one tool, `read_distance`, and rejects unknown tools.

The guarded policy lets approval permit a simulated action only when a new sensor check at commit time also permits it.

## Run locally

Use Python 3.10 or later from the repository root.

```sh
python3 -B examples/mower_challenge/demo.py
python3 -B -m unittest discover -s examples/mower_challenge -v
```

The demo emits one JSON audit event per line using deterministic simulated timestamps.

| Event | Expected result |
| --- | --- |
| Clear preview | `distance_clear` |
| Baseline commit after the person enters and before the alert | Allows simulated motion with `cached_preview_used` |
| Guarded commit at the same time and with the same approval | Denies simulated motion with `person_in_path` |
| Malformed reading with approval | `invalid_distance_type` |
| Timed-out reading with approval | `distance_sensor_timeout` |

The tests also cover stale and future samples, non-finite values, clear-path approval, and the Device tool allowlist.

This Python model illustrates the final safety check and fallback pattern described in [the Aegis requirements](../../docs/REQUIREMENTS.md).

It uses synthetic data and the Python standard library, with no Rust crate linkage, hardware interface, network connection, or real motion.
