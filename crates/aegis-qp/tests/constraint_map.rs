use aegis_linalg::Mat;
use aegis_qp::{remap_multipliers, AdmmBounds, AdmmIterates, AdmmPrimal, QpProblem, RemapError};

fn iterates() -> AdmmIterates<2, 3> {
    AdmmIterates {
        x: Mat {
            data: [[7.0], [8.0]],
        },
        z: Mat {
            data: [[4.0], [5.0], [6.0]],
        },
        u: Mat {
            data: [[1.0], [2.0], [3.0]],
        },
    }
}

#[test]
fn survivors_follow_their_identity_and_stale_rows_are_dropped() {
    let mapped = remap_multipliers::<4>(&[10, 20, 30], &[1.0, 2.0, 3.0], &[30, 10, 40]);
    // Entries past the three next rows stay zero.
    assert_eq!(mapped, Ok([3.0, 1.0, 0.0, 0.0]));
}

#[test]
fn empty_prior_list_starts_every_row_at_zero() {
    assert_eq!(
        remap_multipliers::<3>(&[], &[], &[30, 10, 40]),
        Ok([0.0; 3])
    );
}

#[test]
fn rejects_duplicate_identities_in_either_list() {
    let duplicate = Err(RemapError::DuplicateIdentity { identity: 10 });
    let prior = remap_multipliers::<3>(&[10, 20, 10], &[1.0, 2.0, 3.0], &[10]);
    assert_eq!(prior, duplicate);
    let next = remap_multipliers::<3>(&[10], &[1.0], &[10, 20, 10]);
    assert_eq!(next, duplicate);
}

#[test]
fn rejects_mismatched_lengths_and_lists_over_capacity() {
    let short = remap_multipliers::<3>(&[10, 20], &[1.0], &[10]);
    assert_eq!(short, Err(RemapError::LengthMismatch));
    let long = remap_multipliers::<2>(&[], &[], &[1, 2, 3]);
    assert_eq!(long, Err(RemapError::CapacityExceeded));
    let stale = remap_multipliers::<2>(&[1, 2, 3], &[0.0; 3], &[]);
    assert_eq!(stale, Err(RemapError::CapacityExceeded));
}

#[test]
fn admm_split_and_dual_follow_their_identity() {
    let prior = iterates();
    let mapped = prior.remapped(&[10, 20, 30], &[30, 10, 40]).unwrap();
    assert_eq!(mapped.x, prior.x);
    assert_eq!(mapped.z.data, [[6.0], [4.0], [0.0]]);
    assert_eq!(mapped.u.data, [[3.0], [1.0], [0.0]]);
}

#[test]
fn admm_remap_rejects_duplicates_and_long_prior_lists() {
    let prior = iterates();
    let duplicate = Err(RemapError::DuplicateIdentity { identity: 10 });
    assert_eq!(prior.remapped(&[10, 20, 10], &[10]), duplicate);
    assert_eq!(prior.remapped(&[10], &[10, 20, 10]), duplicate);
    let long = prior.remapped(&[1, 2, 3, 4], &[1]);
    assert_eq!(long, Err(RemapError::CapacityExceeded));
}

#[test]
fn remapped_iterates_reach_the_cold_solution_of_a_reordered_qp() {
    // Minimize x^2 + y^2 - 4x - 6y with x <= 1 and y <= 1; both rows bind.
    let problem = QpProblem {
        h: Mat {
            data: [[2.0, 0.0], [0.0, 2.0]],
        },
        c: Mat {
            data: [[-4.0], [-6.0]],
        },
        a: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        b: Mat {
            data: [[1.0], [1.0]],
        },
        active_rows: 2,
    };
    let mut swapped = problem;
    swapped.a.data.swap(0, 1);
    let bounds = AdmmBounds {
        lower: Mat {
            data: [[f64::NEG_INFINITY]; 2],
        },
        upper: problem.b,
    };
    let zero = AdmmIterates {
        x: Mat { data: [[0.0]; 2] },
        z: Mat { data: [[0.0]; 2] },
        u: Mat { data: [[0.0]; 2] },
    };
    let solve = |problem: &QpProblem<2, 2>, initial| {
        AdmmPrimal::default()
            .solve(problem, &bounds, (1.0, 1e-6), 1e-8, 500, initial)
            .unwrap()
    };
    let prior = solve(&problem, zero).iterates;
    let cold = solve(&swapped, zero);
    let remapped = prior.remapped(&[10, 20], &[20, 10]).unwrap();
    let warm = solve(&swapped, remapped);
    for ([warm], [cold]) in warm.iterates.x.data.into_iter().zip(cold.iterates.x.data) {
        assert!((warm - cold).abs() < 1e-6, "{warm} != {cold}");
    }
    assert!(warm.iterations < solve(&swapped, prior).iterations);
}
