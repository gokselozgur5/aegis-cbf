//! Which words hold "stop" for the guard. It hears the word and does not judge the meaning.

use aegis_guard::voice::says_stop;

/// The sentences among these that are heard differently than `expected`.
fn misheard<'a>(sentences: &[&'a str], expected: bool) -> Vec<&'a str> {
    let wrong = |s: &&str| says_stop(s) != expected;
    sentences.iter().copied().filter(wrong).collect()
}

#[test]
fn stop_is_heard_however_it_is_said_or_shouted() {
    let plain = [
        "stop",
        "Stop.",
        "  STOP!!!  ",
        "stop stop stop",
        "Hey! Stop it!",
    ];
    let longer = ["please stop the mower", "No, no, STOP", "mower,stop\tnow"];
    let drawn_out = ["STOOOOOP", "Ssstop", "sttooopp!", "sto-o-o-op", "st...op"];
    let spelled = [
        "S-T-O-P",
        "S.T.O.P.",
        "s t o p",
        "S, T, O, P!",
        "s - t - o - p",
    ];
    for said in [&plain[..], &longer, &drawn_out, &spelled] {
        assert_eq!(misheard(said, true), Vec::<&str>::new());
    }
}

#[test]
fn stop_that_means_something_else_is_still_heard() {
    // In doubt the mower stops: no "not" before the word and no word after it takes it back.
    let negated = ["do not stop", "Don't! Stop!", "never stop mowing"];
    let other_sense = [
        "the next stop is the gate",
        "it stopped raining",
        "a stop sign",
    ];
    // A letter that is drawn out cannot be told from a double one.
    let inside = ["nonstop", "unstoppable", "stopwatch", "stoop"];
    for said in [&negated[..], &other_sense, &inside] {
        assert_eq!(misheard(said, true), Vec::<&str>::new());
    }
}

#[test]
fn words_without_stop_are_not_taken_for_it() {
    let nothing = ["", "   ", "!?", "go", "start", "hello there", "halt", "dur"];
    let near = [
        "top", "step", "spot", "post", "pots", "sto", "stp", "stomp", "s t o",
    ];
    // Letters of two neighbouring words are not joined.
    let across = [
        "best option",
        "must open the gate",
        "it's top speed",
        "s to p",
    ];
    for said in [&nothing[..], &near, &across] {
        assert_eq!(misheard(said, false), Vec::<&str>::new());
    }
}
