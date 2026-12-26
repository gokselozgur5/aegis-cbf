//! Refusal range of rank-one downdates on a chained and a freshly factored matrix.

use aegis_linalg::{ldlt, AegisError, ColVec, Ldlt, Mat};

fn vector(value: f64) -> ColVec<1> {
    ColVec { data: [[value]] }
}

fn factored(value: f64) -> Ldlt<1> {
    ldlt(&Mat { data: [[value]] }).unwrap()
}

// Factors 2^40 + 4 and removes 2^40, which leaves 4 (to one part in 2^38).
// The scale is then (9/8) 2^40, although the matrix is small again.
fn chained() -> Ldlt<1> {
    let mut factors = factored((1_u64 << 40) as f64 + 4.0);
    factors.rank_one_downdate(&vector(1048576.0)).unwrap();
    factors
}

// 2 (1 - steps / 2^16): on the matrix 4 this leaves about steps / 2^15.
fn near_two(steps: u32) -> ColVec<1> {
    vector(2.0 * (1.0 - f64::from(steps) / 65536.0))
}

#[test]
fn chained_factor_refuses_a_positive_result_and_stays_unchanged() {
    let mut factors = chained();
    let before = factors;

    assert_eq!(
        factors.rank_one_downdate(&near_two(1)),
        Err(AegisError::NotPositiveDefinite)
    );
    assert_eq!(factors, before);
}

#[test]
fn fresh_factor_of_the_same_matrix_accepts_the_same_vector() {
    assert_eq!(factored(4.0).rank_one_downdate(&near_two(1)), Ok(()));
}

#[test]
fn chained_factor_accepts_a_vector_outside_the_range() {
    assert_eq!(chained().rank_one_downdate(&vector(1.0)), Ok(()));
}

// The bound is about 2^-11 (4.88e-4) from the factored diagonal alone and
// (9/8) 2^-11 (5.49e-4) with the share added by the accepted downdate.
#[test]
fn accepted_downdates_widen_the_range() {
    // Leaves about 5.19e-4: above the first bound, below the second.
    assert_eq!(
        chained().rank_one_downdate(&near_two(17)),
        Err(AegisError::NotPositiveDefinite)
    );
    // Leaves about 5.80e-4: above both.
    assert_eq!(chained().rank_one_downdate(&near_two(19)), Ok(()));
}
