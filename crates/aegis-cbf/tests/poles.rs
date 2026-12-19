use aegis_cbf::poles::{expand_poles, PoleError};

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

#[test]
fn preserves_buffer_on_invalid_poles_or_overflow() {
    for (pole, error) in [
        (0.0, PoleError::UnstablePole),
        (-0.0, PoleError::UnstablePole),
        (1.0, PoleError::UnstablePole),
        (f64::NAN, PoleError::NonFinitePole),
        (f64::INFINITY, PoleError::NonFinitePole),
        (f64::NEG_INFINITY, PoleError::NonFinitePole),
    ] {
        let mut coefficients = [-9.0; 4];
        assert_eq!(expand_poles(&[-1.0, pole], &mut coefficients), Err(error));
        assert_eq!(coefficients, [-9.0; 4]);
    }

    for poles in [
        &[-f64::MAX, -2.0][..],
        &[-(0.75 * f64::MAX), -0.75, -0.75][..],
    ] {
        let mut coefficients = [-9.0; 4];
        assert_eq!(
            expand_poles(poles, &mut coefficients),
            Err(PoleError::NonFiniteCoefficient)
        );
        assert_eq!(coefficients, [-9.0; 4]);
    }
}

#[test]
fn preserves_buffer_when_capacity_is_insufficient() {
    let mut coefficients = [-9.0; 2];
    assert_eq!(
        expand_poles(&[-1.0, -2.0], &mut coefficients),
        Err(PoleError::InsufficientCapacity)
    );
    assert_eq!(coefficients, [-9.0; 2]);
    assert_eq!(
        expand_poles(&[], &mut []),
        Err(PoleError::InsufficientCapacity)
    );
}

#[test]
fn rejects_constant_term_rounded_to_zero() {
    let mut coefficients = [-9.0; 4];
    let result = expand_poles(&[-1e-200, -1e-200], &mut coefficients);
    assert_eq!(coefficients, [-9.0; 4]);
    assert_eq!(result, Err(PoleError::ConstantTermUnderflow));
}

#[test]
fn preserves_representable_subnormal_constant_term() {
    let mut coefficients = [-9.0; 4];
    assert_eq!(
        expand_poles(&[-f64::MIN_POSITIVE, -0.5], &mut coefficients),
        Ok(3)
    );
    assert_eq!(coefficients, [f64::MIN_POSITIVE * 0.5, 0.5, 1.0, -9.0]);
}
