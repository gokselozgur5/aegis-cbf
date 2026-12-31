# 0005 · Old readings are counted, then refused

Status: Accepted

## Context

A distance is already old when it arrives. At 1.5 m/s the mower drives 15 cm in 100 ms.

## Decision

Up to 100 ms the guard adds the way both sides may have gone since the reading. Older readings, and readings without an age, are a stop.

## Alternatives

- Accepting older readings with a longer way added needs a guess about what a person does in that time. We do not have data for it.
- Refusing without counting the age below the limit would leave those 15 cm out.

## Consequences

A machine has to deliver its readings within 100 ms. One that is slower stops needlessly and needs faster sensors, not a higher limit.

The mower also drives on until the next frame arrives. The margin is therefore at least the way both sides travel in the longest time between two frames seen so far, never more than the silence limit of the machine. A dock move with the blade off is the exception: its margin stays zero.

## Rules

`old_reading` and `too_close` in the [list of rules](../GUARD_RULES.md).
