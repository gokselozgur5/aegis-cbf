use aegis_qp::remap_multipliers;

#[test]
fn survivors_follow_their_identity_and_stale_rows_are_dropped() {
    let mapped = remap_multipliers::<4>(&[10, 20, 30], &[1.0, 2.0, 3.0], &[30, 10, 40]);
    // Entries past the three next rows stay zero.
    assert_eq!(mapped, Ok([3.0, 1.0, 0.0, 0.0]));
}
