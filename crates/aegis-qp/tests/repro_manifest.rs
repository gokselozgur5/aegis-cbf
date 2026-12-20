use aegis_linalg::Mat;
use aegis_qp::{ActiveSetStep, QpProblem};
use std::env;
use std::process::Command;

const PHASE_ONE: usize = 0;
const MAX_ITER: usize = 3;

fn fixture() -> QpProblem<2, 3> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[-2.0], [-2.0]],
        },
        a: Mat {
            data: [[1.0, 0.0], [2.0, 0.0], [0.0, 1.0]],
        },
        b: Mat {
            data: [[1.0], [2.0], [1.0]],
        },
        active_rows: 3,
    }
}

fn mix(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn fixture_hash(problem: &QpProblem<2, 3>) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for value in problem
        .h
        .data
        .iter()
        .flatten()
        .chain(problem.c.data.iter().flatten())
        .chain(problem.a.data.iter().flatten())
        .chain(problem.b.data.iter().flatten())
    {
        mix(&mut hash, &value.to_bits().to_le_bytes());
    }
    mix(&mut hash, &problem.active_rows.to_le_bytes());
    mix(&mut hash, &PHASE_ONE.to_le_bytes());
    mix(&mut hash, &MAX_ITER.to_le_bytes());
    hash
}

fn capture_trace(problem: &QpProblem<2, 3>) -> (Vec<ActiveSetStep>, [[u64; 1]; 2]) {
    let mut steps = Vec::new();
    let solution = problem
        .solve_active_set_with_trace(PHASE_ONE, MAX_ITER, |step| {
            assert!(steps.len() < MAX_ITER);
            steps.push(step);
        })
        .unwrap();
    let bits = solution.primal.data.map(|[value]| [value.to_bits()]);
    (steps, bits)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BuildMetadata {
    target: String,
    arithmetic: String,
}

fn metadata_ready(meta: &BuildMetadata) -> bool {
    !meta.target.is_empty() && !meta.arithmetic.is_empty()
}

fn rustc_field(verbose: &str, key: &str) -> String {
    verbose
        .lines()
        .find_map(|line| line.strip_prefix(key))
        .unwrap_or("")
        .trim()
        .to_string()
}

fn host_metadata() -> BuildMetadata {
    let verbose = Command::new("rustc")
        .arg("-vV")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .unwrap_or_default();
    let flags = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default();
    BuildMetadata {
        target: rustc_field(&verbose, "host: "),
        arithmetic: format!(
            "debug_assertions={} endian={} rustflags={}",
            cfg!(debug_assertions),
            if cfg!(target_endian = "little") {
                "little"
            } else {
                "big"
            },
            flags
        ),
    }
}

#[test]
fn records_compiler_target_and_arithmetic_options() {
    let meta = host_metadata();
    assert!(metadata_ready(&meta), "missing build metadata: {meta:?}");
    println!("target={} arithmetic={}", meta.target, meta.arithmetic);
}

#[test]
fn passing_fixture_solves_within_the_iteration_bound() {
    let solution = fixture().solve_active_set(PHASE_ONE, MAX_ITER).unwrap();
    assert_eq!(solution.primal.data, [[1.0], [1.0]]);
    assert!(solution.residuals.passes());
}

#[test]
fn records_a_stable_fixture_hash() {
    let hash = fixture_hash(&fixture());
    assert_eq!(hash, fixture_hash(&fixture()));
    assert_ne!(hash, 0);
    println!("fixture_hash={hash:#018x}");
}

#[test]
fn records_each_bounded_iteration_trace() {
    let (steps, bits) = capture_trace(&fixture());
    assert!(!steps.is_empty());
    assert!(steps.len() <= MAX_ITER);
    println!("trace={steps:?} primal_bits={bits:?}");
}

#[test]
fn publishes_the_release_audit_manifest() {
    let meta = host_metadata();
    assert!(metadata_ready(&meta), "missing build metadata: {meta:?}");
    let hash = fixture_hash(&fixture());
    let (steps, bits) = capture_trace(&fixture());
    println!(
        "target={} arithmetic={} fixture_hash={hash:#018x} trace={steps:?} primal_bits={bits:?}",
        meta.target, meta.arithmetic
    );
}

#[test]
fn repeated_runs_on_the_same_target_match() {
    let meta = host_metadata();
    assert!(metadata_ready(&meta), "missing build metadata: {meta:?}");
    let first = capture_trace(&fixture());
    let second = capture_trace(&fixture());
    assert_eq!(first, second);
}

#[test]
fn mutated_trace_is_the_failing_control() {
    let (mut steps, bits) = capture_trace(&fixture());
    let original = (steps.clone(), bits);
    steps[0] = ActiveSetStep::Release { row: 0 };
    assert_ne!((steps, bits), original);
}

#[test]
fn missing_build_metadata_blocks_a_reproducibility_claim() {
    let complete = BuildMetadata {
        target: "host".into(),
        arithmetic: "ieee754".into(),
    };
    assert!(metadata_ready(&complete));
    assert!(!metadata_ready(&BuildMetadata {
        target: String::new(),
        arithmetic: complete.arithmetic.clone(),
    }));
    assert!(!metadata_ready(&BuildMetadata {
        target: complete.target,
        arithmetic: String::new(),
    }));
}
