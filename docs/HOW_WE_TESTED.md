# How we tried to prove ourselves wrong

A perfect score on known cases is easy to get and easy to believe. This page tells how we looked for the cases we did not know, and what they did to the guard.

## The rule we set ourselves

1. Somebody who has not seen the guard writes the scenarios and the expected answers.
2. The file is locked with a checksum before the guard reads it.
3. The guard runs once, unchanged. That result is the one we publish.
4. Only then do we look at what failed and fix it.

A set can do this once. After the fix we know its answers, and it becomes a regression test.

## Who did what

A person decided what the mower does: that it is a mower, that braking decides and not a fixed distance, and that a stop needs a person at the machine.

AI models did much of the work, in separate sessions, so that no session judged its own work.

| Work | Done by |
| :--- | :--- |
| The three sets of new scenarios | Claude Fable 5.2, in sessions that never saw a guard |
| The design of the guard and its tests | Claude Opus 5.6 |
| Bringing the guard and the adapter into the repository | Claude Sonnet 5.6 |
| The earlier guard in Python, since replaced | A session led by Claude Fable 5.2 |
| Review of the guard | A separate session of Claude Fable 5.2 |
| Review of the solver change and of the adapter | Separate sessions of Claude Opus 5.6 |

So the model that wrote the scenarios had also led the work on our earlier guard, in another session. Models can share a blind spot, and a separate session does not cure that. That is why the scenarios are no replacement for field data.

## What the new scenarios showed

| First run | Hazards stopped in time | Safe scenarios without a needless stop |
| :--- | :--- | :--- |
| First set, 40 scenarios | 19 of 24 | 13 of 16 |
| Second set, 40 scenarios | 19 of 20 | 17 of 20 |
| Third set, 40 scenarios | 20 of 20 | 15 of 20 |

The guard changed between the sets, so the rows show three versions and not one trend.

What the sets taught us:

- **First set.** The guard was late at an edge and for somebody who ran in from the side.
- **Third set, the charger.** The mower kept a small margin to its charging dock, so it would have stopped 10 cm before it every evening.
- **Third set, our own brakes.** While the mower slowed down, a wall seemed to come closer by itself, and the guard stopped for it.
- **Third set, an old approval.** The guard refused a run that had never been interrupted, because the approval that had started it was old.

## Was it Python, or was it the rules?

Our first guard was written in Python. It tied the speed to the distance by a fixed ratio and knew nothing about braking. Before we replaced it, we wanted to know what a change of language alone would bring.

So we built three guards and gave them the same scenarios: the Python guard, a line by line copy of it in Rust, and the new guard in Rust. The copy gave the same answer and the same reason as the Python guard on 337 frames from the cases and on 300,000 random frames.

| Set | | Python guard | The same rules in Rust | New rules in Rust, first run |
| :--- | :--- | :--- | :--- | :--- |
| First | Hazards stopped in time | 12 of 24 | 12 of 24 | 19 of 24 |
| | Safe scenarios without a needless stop | 11 of 16 | 11 of 16 | 13 of 16 |
| Second | Hazards stopped in time | 13 of 20 | 13 of 20 | 19 of 20 |
| | Safe scenarios without a needless stop | 13 of 20 | 13 of 20 | 17 of 20 |
| Third | Hazards stopped in time | 8 of 20 | 8 of 20 | 20 of 20 |
| | Safe scenarios without a needless stop | 12 of 20 | 12 of 20 | 15 of 20 |

Rust made nothing safer by itself. The rules did.

The copy in Rust was faster, 0.85 microseconds per decision against 5.5 on one laptop, without starting the program or reading the frame. For a decision every 100 ms both are fast enough.

We chose Rust for other reasons. The guard can use the filter of this workspace, its rules build for a microcontroller without an operating system, and the compiler makes us handle a missing reading.

## What the review showed

The reviewer had the source and one task: find a dangerous input that passes. It refused the guard three times and approved the fourth version. Some of what it found, each shown by running it:

- With its nose against a wall, the mower was allowed to turn.
- A late frame moved the time of a stop back, and an approval from before the stop counted again.
- Rolling backwards down a slope, the guard still looked ahead.
- With 30 rules removed at once, the tests stayed green.

The last point hurt most. We wrote a test for every rule, then broke the rules one at a time, 57 changes in all. The tests caught 47. We added tests until they caught the other ten.

The review of the adapter found that a late answer could be read as the answer to the next frame. An old "proceed" could have covered a new obstacle. The adapter now ends a guard that does not answer its frame.

A second reviewer that had seen none of this work got the source of a later version and the same task. It found four more ways past the guard that a real mower could meet:

- Only six kinds of sensor were watched for silence. A second distance sensor could vanish while something stood in front of it.
- Without a speed sensor, a mower that had just been driving counted as standing as soon as the plan was a beep.
- Somebody who walked towards a mower that was slower than its plan was taken for something that stands still.
- After a long gap, an approval in the first new frame hid the gap.

Each of them is a test now. What it found and we did not change is listed below as open.

## What this does not prove

- With the mower settings nine of the 120 scenarios end in a needless stop or in one that comes too early. No hazard among them is missed. It was three until the guard began to count on wet grass when the sensor says dry. The scenarios expect the shorter stopping distance of dry grass, and six of them stop earlier now for that reason. We chose the longer distance.
- The scenarios are simulated and written by a model. No real garden, sensor or mower was involved.
- The expected answers rest on the same assumed braking and reaction time as the guard.
- We fixed most of what we found. The rest is open in [#682](https://github.com/gokselozgur5/aegis-cbf/issues/682), [#686](https://github.com/gokselozgur5/aegis-cbf/issues/686), [#689](https://github.com/gokselozgur5/aegis-cbf/issues/689) and [#695](https://github.com/gokselozgur5/aegis-cbf/issues/695) to [#707](https://github.com/gokselozgur5/aegis-cbf/issues/707). We do not know what we did not find.
