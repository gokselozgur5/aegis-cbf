use aegis_envelopes::boxbounds::BoxBounds;
use aegis_envelopes::compose::{compose, ComposeError, EnvelopeRows};
use aegis_envelopes::origins::compose_with_origins;

#[test]
fn packed_rows_keep_caller_identifiers_across_an_empty_source() {
    let fixed_only = BoxBounds::<2, 4>::new([1.0, 2.0], [1.0, 2.0]).unwrap();
    let sources = [
        EnvelopeRows::new(&[[1.0, 0.0], [0.0, 1.0]], &[[3.0], [4.0]]).unwrap(),
        EnvelopeRows::from_box(&fixed_only).unwrap(),
        EnvelopeRows::new(&[[-1.0, 0.0]], &[[5.0]]).unwrap(),
    ];
    let (set, origins) = compose_with_origins::<u32, 2, 4, 3>(&[7, 3, 9], &sources).unwrap();
    assert_eq!(set, compose::<2, 4>(&sources).unwrap());
    assert_eq!(origins, [Some((7, 0)), Some((7, 1)), Some((9, 0)), None]);

    let multipliers = [0.0, 0.0, 2.5, 0.0];
    let mut active = multipliers.iter().zip(origins).filter(|(&m, _)| m != 0.0);
    assert_eq!(active.next(), Some((&2.5, Some((9, 0)))));
    assert_eq!(active.next(), None);
}

#[test]
fn reports_the_same_errors_as_compose() {
    let a = [[1.0]; 5];
    let b = [[0.0]; 5];
    let rows = EnvelopeRows::new(&a[..3], &b[..3]).unwrap();
    let more = EnvelopeRows::new(&a[3..], &b[3..]).unwrap();
    let result = compose_with_origins::<u8, 1, 4, 2>(&[1, 2], &[rows, more]);
    assert_eq!(result, Err(ComposeError::CapacityExceeded));

    let low = BoxBounds::<1, 0>::new([2.0], [2.0]).unwrap();
    let high = BoxBounds::<1, 0>::new([3.0], [3.0]).unwrap();
    let sources = [
        EnvelopeRows::from_box(&low).unwrap(),
        EnvelopeRows::from_box(&high).unwrap(),
    ];
    let result = compose_with_origins::<u8, 1, 0, 2>(&[1, 2], &sources);
    assert_eq!(result, Err(ComposeError::ConflictingFixed { axis: 0 }));
}
