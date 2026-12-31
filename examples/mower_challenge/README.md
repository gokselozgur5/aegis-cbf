# Offline mower safety challenge

Compare cached approval with a commit-time safety guard when a person enters a simulated mower's path.

[Architecture and diagrams](ARCHITECTURE.md) · [Submission and verification](SUBMISSION.md)

Use Python 3.10 or later from the repository root.

## Guard and benchmark adapter

The entry for the challenge is the Rust guard in [`crates/aegis-guard`](../../crates/aegis-guard/src). [`adapter.py`](adapter.py) carries the frames of the benchmark to it and its answers back, [`bin`](bin) holds the built programs, and [`cases`](cases) holds the 20 own cases.

`python3 -B -m unittest discover -s examples/mower_challenge`, run from the root of the repository, runs the tests of the adapter, the cases and the demo. The [README of the repository](../../README.md) holds the rules, the results, the benchmark commands and the limits.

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

Select **Practice operator takeover** to try four separately computed approaches.

Choose a scenario and select **Evaluate approach** to see the deciding backend, reason, distance sample and any solver speeds.

Select **Hold** before evaluating to inhibit even a clear approach.

Changing scenarios keeps Hold latched. **Reset rehearsal** releases Hold and leaves the scenario unevaluated.

The browser loads synthetic evidence once from local read-only routes and does not send control commands.

## Command-line replay and tests

```sh
python3 -B examples/mower_challenge/demo.py
python3 -B -m unittest discover -s examples/mower_challenge -v
```

Expect eight audit events in JSON Lines. Node.js enables the browser-script tests in the Python suite.

For a machine-readable comparison, run the following command. It emits four approach records in JSON Lines, the same data the default server returns as an array from `GET /api/approaches`.

```sh
python3 -B examples/mower_challenge/approaches.py
```

## Optional Rust guard

Build the local example and pass its trusted path at server startup.

```sh
cargo build -p aegis-cli --example mower_guard
python3 -B examples/mower_challenge/serve.py --rust-guard target/debug/examples/mower_guard
```

In Rust mode, the fresh 1800 mm case allows 0.50 m/s and the fresh 700 mm case is vetoed after filtering to 0.20 m/s. Python denies the frozen 1800 mm sample and the 200 mm person case before the Rust guard runs.

To reproduce the same comparison from the terminal, pass the same `--rust-guard` argument to `approaches.py`. CI builds the example and runs the Python-to-Rust integration checks.

Use only an executable you trust. The server computes the four results once before listening. A missing or invalid Rust guard denies any case delegated to it.

See the [submission and verification record](SUBMISSION.md) for the exact event trace, audit reasons, permission boundaries and known limitations.

## Optional Foxglove 3D replay

Create a local MCAP file using the [Foxglove Python SDK](https://docs.foxglove.dev/docs/sdk). Use a new output filename for each run.

```sh
python3 -m venv /tmp/aegis-mower-foxglove
/tmp/aegis-mower-foxglove/bin/python -m pip install -r examples/mower_challenge/requirements-foxglove.txt
/tmp/aegis-mower-foxglove/bin/python -B examples/mower_challenge/foxglove_replay.py /tmp/mower-replay.mcap
```

In Foxglove, select **Open local file(s)** and choose the MCAP. Import [foxglove-layout.json](foxglove-layout.json) through **Layouts → Import from file…**, then play at 1×. If the desktop app is unavailable, use the [Foxglove web app](https://app.foxglove.dev/) with local file playback. If layout import is unavailable, add these panels manually.

| Panel | Setting |
| --- | --- |
| 3D | Enable `/mower/scene`, use `world` as the display and fixed frame, and center the view on both lanes. |
| Raw Messages | Subscribe to `/mower/audit` to see the original `at_ms`, stages and decisions. |
| Plot | In a Rust recording, add `/mower/solver.requested_mps` and `/mower/solver.filtered_mps` as points. The vertical axis is in m/s. The default recording has no solver series. |

The synthetic person appears at audit time 20 ms. At 21 ms the cached mower advances in the illustration and the guarded lane stays still with **STOP**. The separate sensor alert arrives at 30 ms. The MCAP spaces distinct audit times two playback seconds apart.

To add the independent 700 mm Rust result, build the example above and record to another file.

```sh
/tmp/aegis-mower-foxglove/bin/python -B examples/mower_challenge/foxglove_replay.py /tmp/mower-replay-rust.mcap --rust-guard target/debug/examples/mower_guard
```

The final playback marker adds the verified 0.50 m/s request and approximately 0.20 m/s filtered speed. This illustrative veto is separate from the 200 mm person-in-path decision. An unavailable solver records a denial without speeds. Recording uses local files and an optional trusted executable.

Run the optional MCAP decode tests in the same environment.

```sh
/tmp/aegis-mower-foxglove/bin/python -B examples/mower_challenge/test_foxglove_replay.py
```
