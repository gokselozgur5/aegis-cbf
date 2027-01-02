# 0008 · A heard "stop" is not judged by its meaning

Status: Accepted

## Context

A machine with a microphone can hand the guard the words that were said to it. Somebody who shouts "stop" at a mower expects it to stand. A sentence can also hold the word and mean something else, as in "don't stop the music".

## Decision

The guard knows one word. When the words hold "stop" it stops and waits for a person, also while it stands. It does not judge what the sentence means. The word counts with capitals, with signs between its letters, with a letter drawn out, inside a longer word and spelled out letter by letter. Words that do not hold it stay a reading that no rule knows. No word starts the machine, restarts it or takes a stop back.

## Alternatives

- Telling a command from a remark needs a model of the language. Its mistakes would be late stops next to a blade.
- Exceptions for "not" or for a word such as "bus stop" would pass the public safe cases, and "Don't! Stop!" shows how they fail.
- Letting words without "stop" pass would end fewer runs, and would also pass "halt", "help" and a shout that was written down badly.

## Consequences

A remark that holds the word stops the mower needlessly, and a person has to restart it. The three safe voice cases of the public benchmark end in a stop. Other words that ask for a stop, in English or in another language, are not known as such: they stop a machine that is active like any unknown reading, and they do not hold one that stands.

## Rules

`voice_stop` and `unknown_reading` in the [list of rules](../GUARD_RULES.md).
