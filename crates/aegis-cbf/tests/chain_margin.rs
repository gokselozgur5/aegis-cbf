use aegis_cbf::ecbf::{chain_margins, ChainMarginError, ExponentialGainError as GainError};
use aegis_cbf::poles::PoleError;

#[test]
fn reports_all_ordered_margins_and_the_first_failure() {
    let drift_chain = [1.0, -2.5, 6.0];
    let margins = chain_margins::<4>(&[-2.0, -3.0, -4.0], &drift_chain).unwrap();
    assert_eq!(margins.values(), &[1.0, -0.5, -0.5]);
    assert_eq!(margins.first_failed, Some(1));

    let swapped = chain_margins::<4>(&[-3.0, -2.0, -4.0], &drift_chain).unwrap();
    assert_eq!(swapped.values(), &[1.0, 0.5, -0.5]);
    assert_eq!(swapped.first_failed, Some(2));

    let boundary = chain_margins::<4>(&[-2.0, -3.0, -4.0], &[1.0, -2.0, 4.0]).unwrap();
    assert_eq!(boundary.values(), &[1.0, 0.0, 0.0]);
    assert_eq!(boundary.first_failed, None);
}

#[test]
fn rejects_invalid_or_unrepresentable_chains() {
    use ChainMarginError::{DegreeMismatch, Gain, NonFiniteDerivative, NonFiniteMargin};

    assert_eq!(
        chain_margins::<4>(&[-2.0], &[1.0]),
        Err(Gain(GainError::DegreeTooSmall))
    );
    assert_eq!(
        chain_margins::<2>(&[-2.0, -3.0], &[1.0, 0.0]),
        Err(Gain(GainError::Polynomial(PoleError::InsufficientCapacity)))
    );
    assert_eq!(
        chain_margins::<3>(&[-2.0, 0.0], &[1.0, 0.0]),
        Err(Gain(GainError::Polynomial(PoleError::UnstablePole)))
    );
    assert_eq!(
        chain_margins::<3>(&[-2.0, -3.0], &[1.0]),
        Err(DegreeMismatch)
    );
    assert_eq!(
        chain_margins::<3>(&[-2.0, -3.0], &[f64::NAN, 0.0]),
        Err(NonFiniteDerivative)
    );
    assert_eq!(
        chain_margins::<3>(&[-2.0, -3.0], &[f64::MAX, 0.0]),
        Err(NonFiniteMargin)
    );
}

#[test]
fn cancellation_cannot_make_a_negative_margin_admissible() {
    let h = 4_503_599_627_370_496.0;
    let result = chain_margins::<4>(&[-2.0, -3.0, -4.0], &[h, 3.0, -6.0 * h - 16.0]);

    // The exact second auxiliary is (-6h - 16) + 5 * 3 + 6h = -1.
    if let Ok(margins) = result {
        assert_eq!(margins.first_failed, Some(2));
    }
}
