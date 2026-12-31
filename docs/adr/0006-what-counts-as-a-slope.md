# 0006 · What counts as a slope

Status: Accepted

## Context

Shaking wheels look like a slope for a moment. In the lawn simulation 192 of 285 needless stops for a steep slope came from shaking and noise alone. Waiting longer removes them, but a slope that is really there must not be missed.

## Decision

Two questions get two filters.

- For the braking distance the slope is the mean of one second, or more when the last five readings are all steeper.
- For `too_steep` it is the steepest of the mean of three seconds, the weakest reading of the last second, and the weakest of the last three minus 1.5 degrees.

With fewer than five readings the newest one or their mean is enough. The second is bounded by time and not only by ten readings: with a frame every 300 ms ten readings would take three seconds.

## Alternatives

Measured on the same 600 gardens per hazard family, with one second of standing before the start:

| For `too_steep` | needless `too_steep` stops | readings that pass on 9 degrees after level ground |
| --- | --- | --- |
| the rule before | 305 | 4 |
| three seconds and three clear readings | 148 | 26 |
| these, and the last five all steeper | 235 | 4 |
| these, and the last second all steeper (chosen) | 154 | 9 |

Using the new filter for the braking distance too was refused: the mower then drove 469 seconds on slopes over the limit and not 402.

## Consequences

With a reading every 100 ms a steady slope less than 1.5 degrees over the limit is noticed up to half a second later than before, and a clearly steeper one two readings sooner. On rough ground whose mean is only just over the limit it can take much longer: a review found a case of 10 seconds with the mean 0.3 degrees over. The braking distance is still checked in every frame. The simulation is preliminary, and a real mower may shake differently.

## Rules

`too_steep` and `too_close` in the [list of rules](../GUARD_RULES.md).
