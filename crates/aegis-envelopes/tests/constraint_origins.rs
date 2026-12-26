use aegis_envelopes::boxbounds::BoxBounds;
use aegis_envelopes::compose::{compose, EnvelopeRows};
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
