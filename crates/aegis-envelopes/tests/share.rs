use aegis_envelopes::share::{allocate, PairShare};

#[test]
fn equal_asymmetric_and_endpoint_allocations_sum_to_one() {
    let cases = [
        (1.0, 1.0, 0.5, 0.5),
        (3.0, 1.0, 0.75, 0.25),
        (1.0, 0.0, 1.0, 0.0),
        (0.0, 1.0, 0.0, 1.0),
        (f64::MAX, f64::MAX, 0.5, 0.5),
    ];
    for (weight_i, weight_j, gamma_ij, gamma_ji) in cases {
        let share = allocate(weight_i, weight_j).unwrap();
        assert_eq!(share, PairShare { gamma_ij, gamma_ji });
        assert_eq!(share.gamma_ij + share.gamma_ji, 1.0);
    }
}
