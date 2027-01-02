# 0004 · A person restarts the machine

Status: Accepted

## Context

The guard stops for a person, a wall or a silent sensor. A moment later the readings may look fine again, because the person bent down, or the sensor missed them.

## Decision

After any stop the machine waits. A fresh approval given at the machine, or a new press of the reset button, starts it again. After the stop button only the reset button does. An approval has to be newer than the stop, and it starts one run.

## Alternatives

- Going on by itself when the way is clear is more comfortable, but it trusts the same sensor that has just been in doubt.
- An approval from a phone does not show that somebody looked at the mower.

## Consequences

A needless stop costs a walk across the lawn, so needless stops are counted and reduced. The limits are not loosened for that.

A new guard runs at once and needs no person to start, unless its first frame reports the lock after power on or another stop. The program counts an approval without a `source` as given at the machine, because the benchmark frames carry none. A real machine has to state the source, or an approval from a phone passes.

## Rules

`waiting_for_person`, `stop_button` and `bad_approval` in the [list of rules](../GUARD_RULES.md).
