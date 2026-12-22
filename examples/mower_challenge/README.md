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

The browser only reads local replay assets and synthetic audit events.

## Command-line replay and tests

```sh
python3 -B examples/mower_challenge/demo.py
python3 -B -m unittest discover -s examples/mower_challenge -v
```

Expect 8 JSON Lines events and 9 passing tests.

See the [submission and verification record](SUBMISSION.md) for the exact event trace, audit reasons, permission boundaries and known limitations.
