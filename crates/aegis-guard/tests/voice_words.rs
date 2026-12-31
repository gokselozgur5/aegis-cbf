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
