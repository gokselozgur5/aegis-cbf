//! Which words hold "stop". The guard hears the word and does not judge what a sentence means.

const STOP: &[u8] = b"stop";

/// How much of "stop" the letters heard so far end with.
#[derive(Default)]
struct Heard {
    last: u8,
    matched: usize,
}

impl Heard {
    /// Takes the next letter, in lower case. True when it completes the word.
    fn hear(&mut self, letter: u8) -> bool {
        // A letter that directly repeats counts once.
        if letter != self.last {
            self.last = letter;
            self.matched = if STOP.get(self.matched) == Some(&letter) {
                self.matched + 1
            } else {
                usize::from(STOP.first() == Some(&letter))
            };
        }
        self.matched == STOP.len()
    }
}

/// True when a word holds "stop", or words of one letter that follow each other spell it.
/// Only ASCII letters count.
pub fn says_stop(words: &str) -> bool {
    let mut spelled = Heard::default();
    words.split_whitespace().any(|word| {
        let mut letters = word
            .bytes()
            .filter(u8::is_ascii_alphabetic)
            .map(|b| b.to_ascii_lowercase());
        let Some(first) = letters.next() else {
            return false;
        };
        if letters.clone().all(|letter| letter == first) {
            return spelled.hear(first);
        }
        spelled = Heard::default();
        let mut said = Heard::default();
        core::iter::once(first).chain(letters).any(|l| said.hear(l))
    })
}
