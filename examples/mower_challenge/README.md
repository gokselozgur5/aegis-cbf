# Offline mower safety challenge

The demo models a mower request, a synthetic person entering its path, a delayed alert, and an operator approving without reviewing.

The read-only mock Device app exposes one tool, `read_distance`, and rejects unknown tools.

The guarded policy lets approval permit a simulated action only when a new sensor check at commit time also permits it.

## Phone or desktop browser

Start the replay server from the repository root.

```sh
python3 -B examples/mower_challenge/serve.py
```

Open [http://127.0.0.1:8000](http://127.0.0.1:8000) on that computer and select **Play replay**.

The timeline uses the same audit events as the command-line demo and spaces distinct timestamps out so you can read the decisions.

The guard's **STOP** alert appears when motion is denied and remains visible when the later sensor alert arrives.

To open it on a phone, connect the phone and computer to the same trusted local network and explicitly bind the server to the computer's LAN address.

```sh
python3 -B examples/mower_challenge/serve.py --host 192.168.1.42
```

Replace `192.168.1.42` with the computer's actual LAN address, then open `http://<computer-LAN-IP>:8000` on the phone.

The browser only reads local replay assets and synthetic audit events.

## Command-line replay and tests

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

The model uses synthetic data and the Python standard library, with no Rust crate linkage, hardware interface, internet dependency, or real motion.
