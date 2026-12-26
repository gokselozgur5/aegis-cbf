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
