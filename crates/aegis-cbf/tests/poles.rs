use aegis_cbf::poles::expand_poles;

#[test]
fn expands_distinct_and_repeated_poles() {
    for (poles, expected) in [
        (&[-2.0, -3.0][..], &[6.0, 5.0, 1.0][..]),
        (&[-1.0, -2.0, -3.0][..], &[6.0, 11.0, 6.0, 1.0][..]),
        (&[-2.0, -2.0, -2.0][..], &[8.0, 12.0, 6.0, 1.0][..]),
        (&[-2.0, -3.0, -2.0][..], &[12.0, 16.0, 7.0, 1.0][..]),
    ] {
        let mut coefficients = [-9.0; 5];
        assert_eq!(expand_poles(poles, &mut coefficients), Ok(expected.len()));
        assert_eq!(&coefficients[..expected.len()], expected);
        assert!(coefficients[expected.len()..].iter().all(|&c| c == -9.0));
    }
}

#[test]
fn supports_empty_product_and_exact_capacity() {
    let mut constant = [-9.0];
    assert_eq!(expand_poles(&[], &mut constant), Ok(1));
    assert_eq!(constant, [1.0]);

    let mut linear = [-9.0; 2];
    assert_eq!(expand_poles(&[-0.5], &mut linear), Ok(2));
    assert_eq!(linear, [0.5, 1.0]);
}
