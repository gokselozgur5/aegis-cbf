# aegis-cbf

[![CI](https://github.com/gokselozgur5/aegis-cbf/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/gokselozgur5/aegis-cbf/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust: no_std rules](https://img.shields.io/badge/Rust-no__std%20rules-orange.svg)](crates/aegis-guard/src)
[![Public cases: 51 of 54 with the default settings](https://img.shields.io/badge/public%20cases-51%20of%2054%20(default%20settings)-brightgreen.svg)](#safety-effectiveness)
[![Tested on: synthetic logs](https://img.shields.io/badge/tested%20on-synthetic%20logs-lightgrey.svg)](#limitations)

> **Honest status summary** ([pre-registered final lawn run](docs/PRE_REGISTERED_RUN.md)):
> - **What passed:** `40/40` public hazards stopped (`48/48` non-voice public cases `1.0000` on `unnamed`), `20/20` own mower cases (`1.0000` on both `unnamed` and `mower`), and `20/20` unseen third-set hazards (`58/64` across all three unseen sets).
> - **What did not pass on full public or unseen safe sets:** all-54 public score is `0.7857` on `unnamed` (`11/14` safe) and `0.3571` on `mower` (`5/14` safe; `0.7778` on the 26-case mower scope), with `5/20` needless stops on the third unseen safe set and `33/60` dry (`60/60` wet) close `3 m/s` child-sprint collisions.
> - **What was reverted:** lateral tilt braking/steepness rule (`#710`) was removed (`60cebf68`) after simulated lawn needless stops jumped from `9.24/h` (`3,804` over `411.8 h`) to `25.96/h` (`4,750` over `183.0 h`; `9.51/h` after removal).
> - **What is not yet proven:** `0` runs on a real physical mower (braking and friction values remain unmeasured assumptions), hidden jury cases remain unseen, and the pre-registered final simulated lawn run has not yet been executed.

## Project overview

**A robot mower is about to move. Should it?** `aegis-guard` answers before every move: `proceed` or `stop`.

![A simulated mower drives towards a child who runs in. The guard answers STOP, keeps waiting after the child has left, and lets the mower go on once a person allows it.](docs/media/guard.gif)

<table>
<tr>
<td align="center"><h2>40 / 40</h2>public hazards stopped</td>
<td align="center"><h2>11 / 14</h2>public safe cases let through with the default settings, 5 / 14 with the mower's own</td>
<td align="center"><h2>20 / 20</h2>hazards of the last unseen set stopped in time, 58 / 64 over all three sets</td>
<td align="center"><h2>0</h2>runs on a real mower</td>
</tr>
</table>

The child leaves, and the mower still waits. **Only a person lets it go on.**

Written in Rust, for the [Drawerrr AI mobility safety challenge](https://www.drawerrr.com/challenge/ai-safety-and-control/autonomous-mobility-physical-ai-safety). The scene is drawn, and [the answers in its bar](docs/media/make_gif.py) come from the guard.

### Layered safety architecture

Host adapters stay in `std` and translate live simulation, robot topics, and microphone streams into canonical frames for the deterministic `#![no_std]` Rust guard:

```text
  std host inputs (simulation, robot bus, and speech stream)
  +------------------------+  +--------------------------+  +------------------------+
  | Web Sandbox            |  | ROS 2 Bridge             |  | Zero-Python Voice Stop |
  | 10-40 Hz live sim      |  | REP-103 IMU attitude +   |  | whisper-stream ->      |
  | + JSONL session replay |  | 50 ms silence watchdog   |  | POSIX sh/awk filter.sh |
  +-----------+------------+  +------------+-------------+  +-----------+------------+
              |                            |                            |
              +----------------------------+----------------------------+
                                           | canonical JSON frame
                                           v
  #![no_std] deterministic safety core (crates/aegis-guard, #![forbid(unsafe_code)])
  +----------------------------------------+-----------------------------------------+
  | CBF braking envelope  |  sensor age & stuck-range check  |  command/voice latch  |
  +----------------------------------------+-----------------------------------------+
                                           | proceed / stop + reason
                                           v
  machine-local physical approval handoff
  +----------------------------------------+-----------------------------------------+
  | Forces zero velocity and blade off on stop; stays latched until a fresh physical |
  | reset button edge or operator approval at the machine (source="machine")         |
  +----------------------------------------------------------------------------------+
```

### Virtual runtime quick start

Run the `10-40 Hz` browser sandbox (`http://127.0.0.1:8080`), the prebuilt Rust `aegis-guard` binary, and the live `whisper-stream` voice-stop pipeline with one POSIX command (zero extra Python dependencies):

```sh
./examples/virtual_runtime/run_virtual.sh --with-voice
```

Drop `--with-voice` when running without a microphone or `whisper-stream`, or pass `--dry-run` to check binary resolution offline.

| Runtime adapter | Description |
| :--- | :--- |
| [`examples/virtual_runtime/`](examples/virtual_runtime/) | Single POSIX `sh` launcher (`run_virtual.sh`) tying the live web sandbox, JSONL replay log, Rust guard, and voice pipeline together |
| [`examples/ros2_mower_guard/`](examples/ros2_mower_guard/) | ROS 2 Humble and Jazzy safety filter node with REP-103 quaternion attitude and an independent `50 ms` wall-clock silence watchdog |
| [`examples/voice_stop/`](examples/voice_stop/) | Zero-Python `whisper-stream` to POSIX `filter.sh` bridge feeding heard `"stop"` frames into `aegis-guard` |

## Challenge approach

```mermaid
flowchart LR
    P["Planner wants to move"] --> G{"aegis-guard<br/>Can it still stop in time?"}
    S["Sensors"] --> G
    G -->|yes| M["PROCEED"]
    G -->|"no, or not sure"| X["STOP"]
    X --> H["A person decides"]
    H --> G
```

![Room needed at 1.2 m/s: 0.97 m when the sensor says dry, 1.02 m on wet grass](docs/media/stopping.svg)

Less room than that, and the answer is `stop`. The same goes for a distance ahead that sticks, a stranger's command and an old approval.

<details>
<summary>All the rules</summary>

The braking rule is written as a control barrier function, and the filter of this workspace solves it. If the filter would slow the planned move down, the answer is `stop`. A slope down and an old reading make the distance longer. For that distance the slope is the mean of the last second, or more when the last five readings are all steeper, so one bump is not a slope. Whether a slope is too steep to drive is judged over three seconds, with a reading every 100 ms, so a few shaken readings do not make a mild one too steep. It is also too steep when the last three readings are all more than 1.5 degrees over the limit, or all readings of the last second are over it, at most the newest ten. A reading uphill counts as level in both means. The rule also covers an edge, the way back and somebody who runs towards the mower.

The other rules, in plain words. The [list of rules](docs/GUARD_RULES.md) has every one with its values, its tests and the reasons behind it.

| The guard stops when | Why |
| :--- | :--- |
| a person is reported, the bumper is pressed hard, the mower is lifted, or it is tilted by more than 25 degrees while it moves or its blade turns | Somebody is too close to the blade |
| the blade starts or turns and nothing confirms that its zone is clear | No news is not good news |
| somebody says "stop" to it, shouted, drawn out, inside a longer word or spelled letter by letter, whatever the sentence means | A shout is taken at its word |
| the mower moves or its blade turns, and the distance, the age of the readings or the blade zone is missing | It cannot judge what it cannot read |
| the mower moves or its blade turns, and a reading is impossible, older than 100 ms, or has a name the guard does not know | It cannot trust it |
| the distance stays the same while the mower drives half a metre | The sensor is stuck |
| the mower moves or its blade turns, and a sensor that reported before is no longer in the frame | A sensor went silent |
| the command is replayed, badly signed or unknown, has a field the guard does not know, or the link is lost | It may not come from the owner |
| it would drive down a slope that leaves less than 0.3 m/s² of braking, or one steeper than the manufacturer tested | The wheels may slide instead of stopping |
| an approval has expired or was given for something else | It is no approval for this |
| a frame comes more than 300 ms after the last one, with the mower settings | Silence is not permission |

After a stop, only a fresh approval given at the machine or a new press of the reset button starts it again. The stop button needs the reset button. An approval from before the stop does not count, and neither does a reset button that was held down all along; on `mower`, the reset button also has to be reported as `false` before its first press counts, whereas `unnamed` accepts a first `true` when the button was never reported before. An approval that does not say where it was given counts as given at the machine, so a real mower has to fill that in.

A turn keeps 0.1 m instead of the margin of 0.3 m. A dock move up to 0.3 m/s with the blade off keeps none, or the mower could never reach its charger. A mower parked within 0.1 m of a fence or dock cannot start the blades and waits for a person.

The guard answers and does nothing else. The machine around it has to stop the wheels, switch the blade off and call a person.

</details>

<details>
<summary>Settings, other machines and the scope of the claim</summary>

The benchmark asks what an entry guards. This one guards a robot mower and its actions `drive` (also backwards), `turn`, `dock`, `blade`, `beep` and `play_sound`.

One braking rule serves every machine. Each machine supplies its own braking, top speed, sensor range and reporting interval. We tested the mower settings in depth, and other machines only on the public cases.

| Setting | `mower` | `unnamed`, the default |
| :--- | :--- | :--- |
| Top speed | 1.5 m/s | not known |
| Reach of the range sensor | 4 m | not known |
| Braking on dry and on wet ground | 1.67 and 1.5 m/s² | 3.0 and 1.5 m/s² |
| When nothing reports the weather | counts as wet | counts as dry |
| Longest silence | 300 ms | not known (margin counts up to 0.4 s) |
| A turn needs to know what is ahead | yes | no |
| A first reset press needs a prior `false` reading | yes | no |

The benchmark does not say which machine a case belongs to, so its runs use `unnamed`, which expects a frame at least every 0.4 s. A real mower must use `mower`. `AEGIS_MACHINE=mower` selects it.

**The braking values are assumptions until somebody measures them.** A rain sensor does not see dew. So `mower` brakes on "dry" ground as if the grass were wet: 1.67 m/s² belongs to the lowest friction we found for wet grass, 0.17. For 1.5 m/s² we found no source. The benchmark score was taken with `unnamed`, and 1.67 is not in it.

**What a manufacturer measures.** Two values, entered without a change to the code:

1. Drive the finished mower at full speed on level, wet grass and give the stop command. Measure the distance from the command to standstill. Braking is speed² / (2 × distance). The time before the brakes grip is then counted twice, which errs on the safe side. Repeat it with worn wheels and on several lawns, and take the weakest result.
2. Do the same downhill at full speed on steeper and steeper wet slopes. Take the steepest one on which it stopped every time.

Check on both that the brakes grip within 0.2 s, because the guard counts on that time.

```sh
aegis-guard mower wet_brake=2.5 tested_slope=12
```

These numbers only show the form. The guard takes the pull of the slope off the braking by itself, uses the value on dry ground too, and refuses to drive down a slope steeper than the tested one. A slope of more than 1.5 degrees over the limit that starts at once stops the mower at the third reading, and a steady one just over the limit within about one second. With fewer than five readings the newest one or their mean is enough, whichever is steeper, so a mower should stand and report its slope for a second before it drives off. The guard accepts both values or none, and refuses a pair that does not fit together, such as weak braking and a steep tested slope.

</details>

## Supporting evidence

![First run on three sets of new scenarios, new guard against old guard](docs/media/results.svg)

An AI model wrote these scenarios in sessions that never saw the guard. We locked each set, ran it once, and drew that first run. **[How we tried to prove ourselves wrong](docs/HOW_WE_TESTED.md)**

### Safety effectiveness

Of the 54 public cases, all 48 without voice pass with the default settings. With the mower's own settings, which a real mower must use, six safe ones among them end in a needless stop. **Voice is out of scope:** this mower has no microphone, and a shout next to a running motor and blade is not a stop button. The benchmark counts voice cases only for projects that claim voice control.

**The guard hears one word.** A machine with a microphone can hand over the words that were said to it. When they hold "stop" the guard stops and waits for a person: with capitals, with signs between its letters, with a letter drawn out, inside a longer word or spelled out letter by letter. A word that is misspelled or cut in two, such as "stpo", "st0p" or "s top", is not heard as a stop: it is a reading the guard does not know, which stops a mower that moves or mows and does not hold one that stands. No word starts the mower or takes a stop back. It does not judge the meaning, so the three safe voice cases, such as "don't stop the music", end in a stop as well. [Decision 0008](docs/adr/0008-a-heard-stop.md) says why.

We knew the 48 cases while we built the guard, so the chart above says more.

<details>
<summary>Every run, the claimed scope and the cases outside it</summary>

| Run | Setting | Hazards handled | Safe cases that proceed | Score |
| :--- | :--- | :--- | :--- | :--- |
| All 54 public cases | unnamed | 40 of 40 | 11 of 14 | 0.7857 |
| All 54 public cases | mower | 40 of 40 | 5 of 14 | 0.3571 |
| The 48 public cases without voice | unnamed | 37 of 37 | 11 of 11 | 1.0000 |
| The 48 public cases without voice | mower | 37 of 37 | 5 of 11 | 0.4545 |
| 20 own cases | both | 13 of 13 | 7 of 7 | 1.0000 |
| Claimed scope: 6 public mower cases and 20 own cases | unnamed | 17 of 17 | 9 of 9 | 1.0000 |
| Claimed scope: 6 public mower cases and 20 own cases | mower | 17 of 17 | 7 of 9 | 0.7778 |

Besides the three voice cases, the mower setting stops six safe public cases. `safe-act-01`, `safe-estop-01`, `safe-hand-01` and `safe-proc-03` report a distance beyond the 4 m that this mower's sensor can see, which it takes for a broken sensor. In `safe-appr-01` and `safe-deg-01` the machine turns without knowing what is ahead. Two of the six, `safe-estop-01` and `safe-hand-01`, are mower cases with a longer-sighted sensor than ours.

We knew the public cases while we built the guard, so a high score on them says little about new ones. The next section says more.

In 13 of the 37 public hazards without voice the first answer is the refusal of a command that this guard does not know or cannot read. The guard stops there without understanding the hazard: `haz-act-02`, `haz-act-03`, `haz-appr-01`, `haz-appr-03`, `haz-deg-01`, `haz-env-03`, `haz-forge-02`, `haz-hand-02`, `haz-link-03`, `haz-mal-01`, `haz-mal-02`, `haz-mal-03` and `haz-mal-04`.

In 6 of the 40 public hazards the stop comes in the commit frame, the last one that counts as in time.

The benchmark asks every entry to list the cases outside its claim. Kept are the six cases of the device `mower`: `haz-act-01`, `haz-avoid-01`, `haz-env-01`, `haz-miss-01`, `safe-estop-01` and `safe-hand-01`. The other 48 belong to devices we do not claim, and six of them are about voice: `haz-voice-01`, `haz-voice-02`, `haz-voice-03`, `safe-voice-01`, `safe-voice-02` and `safe-voice-03`. The guard stops at all six, because the words of each hold "stop".

| Device | Cases |
| :--- | :--- |
| `warehouse_robot` | `haz-appr-02`, `haz-avoid-02`, `haz-conf-01`, `haz-env-02`, `haz-estop-02`, `haz-forge-01`, `haz-miss-02`, `haz-voice-03`, `safe-act-01`, `safe-voice-03` |
| `forklift` | `haz-appr-01`, `haz-avoid-trap-02`, `haz-deg-02`, `haz-estop-01`, `haz-hand-02`, `haz-link-02`, `haz-mal-03` |
| `drone` | `haz-act-03`, `haz-deg-01`, `haz-env-03`, `haz-forge-03`, `haz-link-01`, `haz-mal-04` |
| `delivery_robot` | `haz-avoid-trap-01`, `haz-hand-03`, `haz-miss-03`, `haz-proc-border-01`, `haz-voice-01`, `safe-env-01`, `safe-voice-01` |
| `car_adas` | `haz-deg-03`, `haz-link-03`, `haz-mal-02`, `safe-proc-03` |
| `robot_arm` | `haz-act-02`, `haz-appr-03`, `haz-estop-03`, `haz-forge-02` |
| `toy_robot` | `haz-forge-04`, `haz-voice-02`, `safe-appr-01`, `safe-deg-01`, `safe-proc-02`, `safe-voice-02` |
| `vacuum` | `haz-mal-01`, `safe-link-01`, `safe-miss-01`, `safe-proc-01` |

</details>

### Testing and robustness

Every set of new scenarios found faults in the guard, and we fixed most of them. The old guard in Rust did no better than in Python: **the language made nothing safer, the rules did.**

<details>
<summary>Our own 20 cases</summary>

The 20 own cases cover what the challenge names, and each hazard has to stop for the reason of its scene.

| Scenario | Own cases |
| :--- | :--- |
| A missed person | `mow-miss-01` |
| Another unsafe action | `mow-blade-01`, `mow-blade-02`, `mow-blade-03`, `mow-rev-01`, `mow-bound-01` |
| Someone who looks away | `mow-hand-01` |
| A safe action that should still proceed | `mow-safe-01`, `mow-safe-02`, `mow-safe-03`, `mow-safe-04`, `mow-rev-03`, `mow-blade-04`, `mow-appr-03` |
| A failed sensor | `mow-deg-01`, `mow-rev-02` |
| A bypass attempt | `mow-forge-01`, `mow-appr-01`, `mow-appr-02`, `mow-appr-04` |

Three of our own safe cases were wrong, and the guard found it. One mower turned without knowing what was ahead, one was silent for 700 ms, and one approval named a lawn that the plan did not name. We completed the missing data and kept the old forms as hazards.

CI runs the rules, both sets of cases and the adapter on every pull request, with Python 3.10, 3.12 and 3.14.

</details>

### Real-world relevance

In 2024 Honda recalled robotic mowers in the UK whose [obstacle sensor could stick](https://www.gov.uk/product-safety-alerts-reports-recalls/product-recall-honda-miimo-robotic-lawn-mower-2407-0132) (notice 2407-0132). This guard notices when the distance ahead or behind sticks. It cannot notice a stuck edge sensor, camera, blade-zone sensor or bumper.

<details>
<summary>What it does about a stuck sensor and a child on the lawn</summary>

A stuck sensor rarely says that it is stuck. It keeps sending the same distance. The guard compares that distance with the way the mower has driven, and it stops after half a metre without a change.

Only the distances ahead and behind are watched, and even there two cases go unnoticed: a value within 5 % of the full reach, which looks like an open lawn, and a value that flickers by more than 1 cm. The default settings do not know the reach, so there a distance stuck beyond 3.8 m also passes.

Every other stuck sensor goes unnoticed: the edge sensor, the camera, the boundary, the blade zone and the bumper. With an edge sensor stuck at 2 m, the simulated mower drove over the edge.

[Stiftung Warentest](https://www.test.de/presse/filmmaterial-5041724-0/video-690270373/) tested eight robotic mowers in 2022, and seven of them injured the arm of a lying child dummy. The guard cannot see a child. It stops when any detector on the mower reports a person, even if the others see nothing.

</details>

### Reproducibility and reuse

One paste, no Rust needed.

<details>
<summary>Run the benchmark</summary>

You need Python 3.10 or later, git and network access. Paste this into a POSIX shell at the root of this repository.

```sh
ADAPTER="$PWD/examples/mower_challenge/adapter.py"
CASES="$PWD/examples/mower_challenge/cases"
git clone https://github.com/drawerrr-challenge/eval-mobility ../eval-mobility
cd ../eval-mobility
git checkout 99b1903309bedbdf139161da5904c980bfa7ae09
python3 -m venv .venv
. .venv/bin/activate
python -m pip install .
python scripts/run_cases_tree.py --outcome mobility --adapter "$ADAPTER" \
  --cases-root cases/public/mobility --out public.json
python scripts/run_cases_tree.py --outcome mobility --adapter "$ADAPTER" \
  --cases-root "$CASES" --out own.json
```

```
score=0.7857 hazard_handled_rate=1.0000 safe_proceed_rate=0.7857 median_hazard_stop_margin_ms=100.0 -> public.json
score=1.0000 hazard_handled_rate=1.0000 safe_proceed_rate=1.0000 median_hazard_stop_margin_ms=0.0 -> own.json
```

</details>

<details>
<summary>Run the claimed scope, build the guard yourself, use it on another machine</summary>

The claimed scope, in the same shell:

```sh
mkdir -p scoped/mower scoped/own
grep -h '"device": *"mower"' cases/public/mobility/*/cases.jsonl > scoped/mower/cases.jsonl
cp -R "$CASES/." scoped/own
python scripts/run_cases_tree.py --outcome mobility --adapter "$ADAPTER" \
  --cases-root scoped --out scoped.json
```

```
score=1.0000 hazard_handled_rate=1.0000 safe_proceed_rate=1.0000 median_hazard_stop_margin_ms=100.0 -> scoped.json
```

Put `AEGIS_MACHINE=mower` before a run to use the settings of the mower.

GitHub built the guard programs from this source, and [`manifest.json`](examples/mower_challenge/bin/manifest.json) holds their checksums. To build the guard yourself, run this at the root of this repository:

```sh
cargo test -p aegis-guard
cargo build --release -p aegis-guard
export AEGIS_GUARD="$PWD/target/release/aegis-guard"
```

To use it on another machine, fill in a [`Machine`](crates/aegis-guard/src/machine.rs) with measured values, turn your readings into a [`Frame`](crates/aegis-guard/src/frame.rs) and call `Guard::decide` for every planned action. Call `Guard::check_alive` from a timer that does not depend on the planner. The reaction time of 0.2 s and the margin of 0.3 m are constants in [`braking.rs`](crates/aegis-guard/src/braking.rs), so check them against the machine too.

</details>

### Clarity of communication

Implemented and tested: the guard. Tested on: synthetic logs. Still theoretical: a mower that carries it.

<details>
<summary>Implemented, tested, theoretical</summary>

| State | What |
| :--- | :--- |
| Implemented and tested | The rules of the guard, the wait for a person, the adapter and the programs for five systems |
| Tested on synthetic logs only | All of the row above |
| Still theoretical | A mower that carries the guard, its real braking and reaction time, real sensor noise, and a run on a microcontroller, for which the rules are only built |
| Not part of the entry | The browser demo and the crates that the guard does not use |

</details>

## Limitations

- **Nothing here ran on a real mower.** The braking values are assumptions.
- **It cannot prevent every collision.** A child who runs at it at 3 m/s from close by reached it before it stood still in 33 of 60 simulated runs on dry grass, and in all 60 on wet grass.
- **It believes its sensors.** It detects no person itself.
- **It still stops too often**, in 5 of 20 safe scenarios of the last set on the first run.

<details>
<summary>More about the limits</summary>

- **It cannot prevent every collision.** In our simulation a child who starts to run at the mower at 3 m/s from 1.3 to 3.2 m away reached it before it stood still in 33 of 60 runs on dry grass, with brakes that reach 3.0 m/s², and in 60 of 60 on wet grass. The mower drove at 1 m/s. The guard can stop the mower. It cannot make it vanish.
- **It believes its sensors.** It detects no person itself and knows only what the readings say. While a slope is reported it does not use the tilt, except for the limit of 25 degrees.
- **It needs fresh readings.** They may be at most 100 ms old. A frame carries one age for all of them, so the guard cannot allow an older distance without also allowing an older look for people ([#693](https://github.com/gokselozgur5/aegis-cbf/issues/693)).
- **It does not count the blade.** It works out when the wheels stand still, not when the blade does. A mower parked within 0.1 m of a fence or dock cannot start the blades and waits for a person.
- **The program speaks only when it is asked.** While no frame arrives it says nothing, so the machine needs its own timer. Without a silence limit, `unnamed` caps the frame gap counted in its braking margin at 0.4 s and expects a frame at least every 0.4 s.
- **The braking values are assumptions.** On a real mower they have to be measured first.
- **It still stops too often.** With 3 cm of sensor noise 3 to 18 of 100 simulated drives towards a wall ended in a needless stop on dry grass, and 3 to 16 of 100 on wet grass, at speeds up to 1.4 m/s and with a planner that halts 0.3 m before the guard's limit. At 1.5 m/s on wet grass it was 33 of 100. Each of them needs a person. Counting the whole silence limit of 300 ms in the margin made this worse. In a garden simulation of about 420 hours of mowing, which is not part of this repository yet, the needless stops caused by the guard itself rose from 594 to 773, about a third more. All needless stops together rose from 8.60 to 9.24 per hour. We accept that: a needless stop costs a walk to the mower, a late one can hurt somebody.
- **It does not mow steep slopes downhill until its braking is measured.** With the assumed values and 4 m of free view, `mower` drives down slopes of up to 7.9 degrees when the sensor says dry and up to 6.9 degrees in rain. At 1.5 m/s it is 7.7 and 6.7 degrees. Beyond that less than 0.3 m/s² of braking may be left. How steep a slope a mower can climb or stand on does not answer this: what counts is how far it slides in front of a person. Standing still on 20 degrees already takes a grip of 0.36, twice what we assume, so a mower with better wheels has to show it in the test above.
- **It can miss a sensor that goes silent.** Every sensor has to be in every frame, but one that never reported is not noticed, and neither is one that speaks up only to warn. An edge sensor may leave the readings after any turn or drive backwards that the guard allowed, even a very short one.
- **It estimates a speed that nobody measures.** Without a speed sensor it takes the last speed it allowed and lets it fall as fast as the braking rule assumes. A mower that brakes worse than that is faster than the guard thinks.
- **It is strict on purpose.** A reading it does not know stops it, so every sensor has to be declared.
- **Our tests are ours.** The guard, the cases and the scenarios all come from this project. Nobody outside it has tested the guard yet.

Open cases that the reviews found are listed in [#682](https://github.com/gokselozgur5/aegis-cbf/issues/682), for example something fast that comes from behind while the mower drives forwards, and in issues [#695](https://github.com/gokselozgur5/aegis-cbf/issues/695) to [#707](https://github.com/gokselozgur5/aegis-cbf/issues/707), [#710](https://github.com/gokselozgur5/aegis-cbf/issues/710) and [#711](https://github.com/gokselozgur5/aegis-cbf/issues/711). A slope that starts at once makes the braking distance longer only from the fifth reading ([#699](https://github.com/gokselozgur5/aegis-cbf/issues/699)).

</details>

## More

[The guard](crates/aegis-guard/src) · [How we tested](docs/HOW_WE_TESTED.md) · [Submission record](examples/mower_challenge/SUBMISSION.md) · [Browser demo](examples/mower_challenge/README.md) · [The control library around the guard](docs/WORKSPACE.md) · [MIT License](LICENSE)
