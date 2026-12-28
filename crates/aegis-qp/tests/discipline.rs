//! Bare-metal resource and termination evidence for the mathematical crates.

use aegis_linalg::{AegisError, Mat};
use aegis_qp::{
    ActiveSetError, AdmmBounds, AdmmIterates, AdmmPrimal, AdmmResumeError, AdmmState, QpProblem,
};
use std::{fs, path::Path};

const MATH_CRATES: [&str; 7] = [
    "aegis-linalg",
    "aegis-qp",
    "aegis-cbf",
    "aegis-mpc",
    "aegis-geom",
    "aegis-envelopes",
    "aegis-ffi",
];
/// Returns every manifest line that pulls in a package from outside the workspace.
fn outside_dependencies(manifest: &str) -> Vec<String> {
    let is_linked = |name: &str| name == "dependencies" || name == "build-dependencies";
    let bare = |part: &str| {
        let quoted = |c: char| c.is_whitespace() || c == '"' || c == '\'';
        is_linked(part.trim_matches(quoted))
    };
    let mut linked = false;
    let mut offending = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            let header = header.split(']').next().unwrap_or(header);
            let mut parts = header.split('.').rev();
            linked = parts.next().is_some_and(bare);
            // A `[dependencies.name]` table could hide its source on a later line.
            if parts.next().is_some_and(bare) {
                offending.push(line.to_string());
            }
        } else {
            let key = line.split('=').next().unwrap_or(line);
            let dotted = key.split('.').rev().skip(1).any(bare);
            let code = line.split('#').next().unwrap_or(line);
            let outside = !MATH_CRATES
                .iter()
                .any(|name| code.contains(&format!("path = \"../{name}\"")));
            if (linked && outside) || (!linked && dotted) {
                offending.push(line.to_string());
            }
        }
    }
    offending
}

#[test]
fn manifest_checker_reports_an_outside_package() {
    let manifest = "[dependencies]\nserde = \"1\"";
    assert_eq!(outside_dependencies(manifest), ["serde = \"1\""]);
    for (manifest, line) in [
        ("[ dependencies ]\nserde = \"1\"", "serde = \"1\""),
        (
            "dependencies.serde = \"1\"\n[package]",
            "dependencies.serde = \"1\"",
        ),
        (
            "[dependencies]\nserde = \"1\" # path = \"../aegis-x",
            "serde = \"1\" # path = \"../aegis-x",
        ),
    ] {
        assert_eq!(outside_dependencies(manifest), [line], "{manifest}");
    }
    let dev = "[dev-dependencies]\nserde = \"1\"";
    assert!(outside_dependencies(dev).is_empty());
}

#[test]
fn manifest_checker_accepts_only_math_crate_paths() {
    let viz = "aegis-viz = { path = \"../aegis-viz\" }";
    let linalg = "[dependencies]\naegis-linalg = { path = \"../aegis-linalg\" }";
    let manifest = format!("[dependencies]\n{viz}");
    assert_eq!(outside_dependencies(&manifest), [viz]);
    assert!(outside_dependencies(linalg).is_empty());
}

fn assert_no_heap_imports(name: &str, directory: &Path) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            assert_no_heap_imports(name, &path);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            for line in fs::read_to_string(&path).unwrap().lines() {
                let banned = ["extern crate alloc", "extern crate std"];
                let found = banned.iter().any(|import| line.contains(import));
                assert!(!found, "{name}: {}: {line}", path.display());
            }
        }
    }
}

#[test]
fn math_crates_stay_self_contained_without_a_heap() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in MATH_CRATES {
        let root = crates.join(name);
        let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
        let offending = outside_dependencies(&manifest);
        assert!(offending.is_empty(), "{name}: {}", offending[0]);
        let library = fs::read_to_string(root.join("src/lib.rs")).unwrap();
        let no_std = library.lines().any(|line| line.trim() == "#![no_std]");
        assert!(no_std, "{name}: src/lib.rs lacks #![no_std]");
        assert_no_heap_imports(name, &root.join("src"));
    }
}

fn col(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn scalar_problem(a: f64, b: f64) -> QpProblem<1, 1> {
    QpProblem {
        h: col(2.0),
        c: col(-3.0),
        a: col(a),
        b: col(b),
        active_rows: 1,
    }
}

#[test]
fn iterative_backends_report_an_explicit_status_at_their_budget() {
    let problem = scalar_problem(2.0, 1.0);
    let bounds = AdmmBounds {
        lower: col(f64::NEG_INFINITY),
        upper: problem.b,
    };
    let zero = AdmmIterates {
        x: col(0.0),
        z: col(0.0),
        u: col(0.0),
    };
    let cold = AdmmState::cold(zero, 1, 3.0, 0.5);
    let admm = AdmmPrimal::default().resume(&problem, &bounds, (3.0, 0.5), 0.0, 3, cold);
    let Err(AdmmResumeError::IterationLimitReached { state }) = admm else {
        panic!("ADMM with budget 3: {admm:?}");
    };
    assert_eq!(state.iterations, 3);
    println!("admm budget=3 status=IterationLimitReached");

    let active = problem.solve_active_set(8, 0);
    assert_eq!(active, Err(ActiveSetError::IterationLimitReached));
    println!("active-set budget=0 status=IterationLimitReached");

    // The origin violates -x <= -1, so it must not be returned as a solution.
    let outside = scalar_problem(-1.0, -1.0);
    let exhausted = AegisError::IterationLimitReached;
    assert_eq!(outside.feasible_start(0), Err(exhausted));
    println!("phase-one budget=0 status=IterationLimitReached");
    assert_eq!(
        outside.solve_active_set(0, 8),
        Err(ActiveSetError::FeasibleStart(exhausted))
    );
    println!("active-set phase-one-budget=0 status=FeasibleStart(IterationLimitReached)");
}
