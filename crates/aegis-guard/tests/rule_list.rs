//! Compares docs/GUARD_RULES.md with the code, so that the list stays true.
use std::collections::BTreeSet;
use std::fs::read_to_string;

const LIST: &str = include_str!("../../../docs/GUARD_RULES.md");

fn source(path: &str) -> String {
    read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_default()
}

/// The texts between backticks.
fn quoted(text: &str) -> impl Iterator<Item = &str> {
    text.split('`').skip(1).step_by(2)
}

#[test]
fn every_reason_has_one_rule_and_every_rule_a_reason() {
    let frame = source("src/frame.rs");
    let reasons: BTreeSet<&str> = frame
        .lines()
        .filter_map(|l| l.trim().strip_prefix("Self::")?.split_once("=> \""))
        .map(|(_, name)| name.trim_end_matches("\","))
        .collect();
    assert!(reasons.contains("too_close"));
    let rules: Vec<&str> = LIST.split("\n### `").skip(1).collect();
    let listed: BTreeSet<&str> = rules.iter().filter_map(|r| r.split('`').next()).collect();
    assert_eq!(listed, reasons);
    assert_eq!(rules.len(), listed.len(), "a rule is listed twice");
    for rule in rules {
        assert!(rule.contains("**shall**"), "no sentence: {rule}");
        assert!(rule.contains("- Tests: `"), "no test: {rule}");
    }
}

#[test]
fn every_listed_test_exists() {
    let tests = LIST.lines().flat_map(quoted).filter(|q| q.contains("::"));
    for (file, name) in tests.filter_map(|t| t.split_once("::")) {
        let code = source(&format!("tests/{file}.rs"));
        let head = format!("#[test]\nfn {name}()");
        assert!(code.contains(&head), "no test {file}::{name}");
    }
}

#[test]
fn every_listed_value_is_the_one_in_the_code() {
    let code: String = ["braking", "guard", "machine", "motion", "slope", "track"]
        .map(|file| source(&format!("src/{file}.rs")))
        .concat();
    let mut seen = 0;
    for (before, after) in LIST.match_indices("` = ").map(|(i, _)| LIST.split_at(i)) {
        let name = before.rsplit('`').next().unwrap_or_default();
        let word = after[4..]
            .split([' ', ',', '\n'])
            .next()
            .unwrap_or_default();
        let Ok(listed) = word.trim_end_matches('.').parse::<f64>() else {
            continue;
        };
        let real = code
            .split_once(&format!("const {name}: "))
            .and_then(|(_, rest)| rest.split_once("= ")?.1.split_once(';'))
            .and_then(|(value, _)| value.parse::<f64>().ok());
        assert_eq!(real, Some(listed), "{name}");
        seen += 1;
    }
    assert!(seen > 15, "only {seen} values were compared");
}
