use aegis_linalg::Mat;
use aegis_qp::{remap_multipliers, AdmmIterates, RemapError};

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
