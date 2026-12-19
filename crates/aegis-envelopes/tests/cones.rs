use aegis_envelopes::cones::{evaluate, ConeError};

#[test]
fn rejects_squared_radius_rounded_to_zero() {
    assert_eq!(
        evaluate([0.0; 3], [0.0; 3], f64::MIN_POSITIVE),
        Err(ConeError::Unrepresentable)
    );
}

#[test]
fn rejects_squared_separation_rounded_to_zero() {
    assert_eq!(
        evaluate([f64::MIN_POSITIVE, 0.0, 0.0], [0.0; 3], 0.0),
        Err(ConeError::Unrepresentable)
    );
}
