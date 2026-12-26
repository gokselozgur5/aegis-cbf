use aegis_cbf::alpha::{GainError, PiecewiseLinearGain};

#[test]
fn follows_continuous_strictly_increasing_segments_through_every_knot() {
    let curve =
        PiecewiseLinearGain::new([(-2.0, -6.0), (0.0, 0.0), (1.0, 2.0), (3.0, 3.0)]).unwrap();
    let step = 1.0 / 1024.0;
    let knots = [
        (-2.0, -6.0, 3.0, 3.0),
        (0.0, 0.0, 3.0, 2.0),
        (1.0, 2.0, 2.0, 0.5),
        (3.0, 3.0, 0.5, 0.5),
    ];
    let mut previous = f64::NEG_INFINITY;
    for (h, value, left_slope, right_slope) in knots {
        for (input, expected) in [
            (h - step, value - step * left_slope),
            (h, value),
            (h + step, value + step * right_slope),
        ] {
            let actual = curve.evaluate(input).unwrap();
            assert_eq!(actual, expected);
            assert!(actual > previous);
            previous = actual;
        }
    }
}

#[test]
fn rejects_invalid_knots_and_slopes() {
    for knots in [
        [(-1.0, -1.0), (1.0, 1.0), (2.0, 2.0)],
        [(-1.0, -1.0), (0.0, 0.5), (2.0, 2.0)],
        [(0.0, 0.0), (1.0, 1.0), (1.0, 2.0)],
        [(0.0, 0.0), (2.0, 1.0), (1.0, 2.0)],
        [(0.0, 0.0), (1.0, 1.0), (2.0, 0.5)],
        [(0.0, 0.0), (1.0, 1.0), (2.0, 1.0)],
        [(0.0, 0.0), (1.0, 1.0), (f64::NAN, 2.0)],
        [(0.0, 0.0), (1.0, 1.0), (2.0, f64::INFINITY)],
    ] {
        assert_eq!(
            PiecewiseLinearGain::new(knots),
            Err(GainError::InvalidCoefficient)
        );
    }
    assert_eq!(
        PiecewiseLinearGain::new([(0.0, 0.0)]),
        Err(GainError::InvalidCoefficient)
    );
}

#[test]
fn preserves_checked_evaluation_errors_and_signed_zero() {
    let curve = PiecewiseLinearGain::new([(-1.0, -0.25), (0.0, 0.0), (1.0, 2.0)]).unwrap();
    assert_eq!(curve.evaluate(f64::NAN), Err(GainError::NonFiniteInput));
    assert_eq!(
        curve.evaluate(f64::MAX),
        Err(GainError::UnrepresentableResult)
    );
    assert_eq!(
        curve.evaluate(-f64::from_bits(1)),
        Err(GainError::UnrepresentableResult)
    );
    assert_eq!(
        curve.evaluate(-0.0).unwrap().to_bits(),
        (-0.0_f64).to_bits()
    );
}
