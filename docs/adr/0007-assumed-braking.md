# 0007 · Weak brakes are assumed until they are measured

Status: Accepted

## Context

We have no mower to measure. How far one slides on wet grass decides whether it stops in front of a person.

## Decision

The settings `mower` assume 1.67 m/s² when the rain sensor says dry, from the lowest friction we found for wet grass, because that sensor does not see dew. In rain and in unknown weather they assume 1.5 m/s², which has no source. Driving down a slope needs 0.3 m/s² of braking left. A manufacturer replaces the assumptions with two measured values: the weakest braking on level wet grass and the steepest slope tested.

## Alternatives

- Values for dry grass would give fewer stops, and be wrong on a morning with dew.
- A fixed limit in degrees would ignore how well the machine brakes.
- Advertised slopes say what a mower can climb, not how far it slides.

## Consequences

Until it is measured, a mower that reports its slope or tilt drives down no slope steeper than 7.9 degrees when dry and 6.9 degrees in rain. A mower that reports neither counts as standing on level ground, so for it the guard sets no slope limit.

## Rules

`too_steep` and `too_close` in the [list of rules](../GUARD_RULES.md).
