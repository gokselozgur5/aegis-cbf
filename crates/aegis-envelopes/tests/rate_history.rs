use aegis_envelopes::boxbounds::BoxBounds;
use aegis_envelopes::slew::{SlewError, SlewHistory};

#[test]
fn references_bounds_to_the_initial_command() {
    let history = SlewHistory::new([0.0]).unwrap();
    assert_eq!(history.last_accepted(), [0.0]);
    assert_eq!(
        history.bounds::<2>([-10.0], [10.0], [-1.0], [1.0], 1.0),
        Ok(BoxBounds::new([-1.0], [1.0]).unwrap())
    );
}

#[test]
fn rejects_a_nonfinite_initial_command() {
    assert_eq!(
        SlewHistory::new([0.0, f64::NAN]),
        Err(SlewError::NonFinitePrevious { axis: 1 })
    );
}

#[test]
fn rejected_request_never_becomes_the_next_reference() {
    let mut history = SlewHistory::new([0.0]).unwrap();
    let (lower, upper, down, up) = ([-10.0], [10.0], [-1.0], [1.0]);
    assert_eq!(history.accept([1.0], lower, upper, down, up, 1.0), Ok(()));
    assert_eq!(
        history.accept([5.0], lower, upper, down, up, 0.5),
        Err(SlewError::OutsideBox { axis: 0 })
    );
    assert_eq!(history.last_accepted(), [1.0]);
    assert_eq!(
        history.bounds::<2>(lower, upper, down, up, 2.0),
        Ok(BoxBounds::new([-1.0], [3.0]).unwrap())
    );
}
