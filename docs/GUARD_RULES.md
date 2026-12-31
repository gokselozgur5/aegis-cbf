# The rules of the guard

This is the complete list of what makes the guard say `stop`. Search here before you add a rule: by the reason, by the reading, or by the value.

Each rule is one sentence in [EARS](https://alistairmavin.com/ears/) form: **while** a state lasts, **when** something happens, **if** something unwanted is true, the guard **shall** do one thing. The heading is the word the program answers with. A test compares this list with the code: every reason has to be here, and every test and value named here has to exist.

## How to add a rule

1. Search this page. If a rule covers the case, change that rule and its tests.
2. If none does, open an issue with the smallest input on which today's answer is wrong.
3. Write the sentence here, and a test that fails without the rule.
4. Add the reason to `Reason` in `frame.rs` and the check to `objection` in `guard.rs` if it always holds, or to `motion.rs` if it holds only while the machine is active. The order of the checks decides which reason is reported.
5. If somebody could reasonably have chosen otherwise, write a [decision record](adr/README.md) and link it here.
6. Count harms and needless stops in the lawn simulation before and after.

## Words

- **Active**: the machine drives, turns, docks or still rolls, its blade is on or starts, or its measured speed went missing.
- **Moving**: active, but not because of the blade alone.
- **Braking distance**: `REACTION_S` = 0.2 s at the present speed, plus braking on this ground and slope, plus the way both sides have gone since the reading, plus the margin.

Values are written as `NAME` = value, with the name they have in the code. Values of one machine are in `machine.rs`.
