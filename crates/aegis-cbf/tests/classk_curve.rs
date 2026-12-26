use aegis_cbf::alpha::{GainError, PiecewiseLinearGain};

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
