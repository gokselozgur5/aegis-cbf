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

#[test]
fn never_decreases_between_adjacent_inputs() {
    let curve = PiecewiseLinearGain::new([
        (0.0, 0.0),
        (0.19085983394001577, 7.670647005624724),
        (1.1289363501108554, 15.859801848238543),
    ])
    .unwrap();
    // A rounding-sensitive input near the middle of the second segment.
    let h = f64::from_bits(0x3fe5_1de2_9a7e_2539);
    let next = f64::from_bits(h.to_bits() + 1);
    assert!(curve.evaluate(next).unwrap() >= curve.evaluate(h).unwrap());
}
