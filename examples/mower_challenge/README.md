# Offline mower safety challenge

Compare cached approval with a commit-time safety guard when a person enters a simulated mower's path.

Use Python 3.10 or later from the repository root.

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
