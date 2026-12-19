use aegis_envelopes::boxbounds::BoxBounds;
use aegis_envelopes::compose::{compose, ComposeError, EnvelopeRows};
use aegis_envelopes::planes::KeepInPlane;
use aegis_envelopes::slew::intersect;

fn with_mixed_sources(check: impl FnOnce(&[EnvelopeRows<'_, 3>])) {
    let bounds = BoxBounds::<3, 4>::new([-2.0, -2.0, 1.0], [2.0, 2.0, 1.0]).unwrap();
    let slew = intersect::<3, 4>(
        [-2.0, 0.0, -2.0],
        [2.0, 2.0, 2.0],
        [0.0, -1.0, 0.0],
        [-1.0, -1.0, -2.0],
        [1.0, 1.0, 2.0],
        1.0,
    )
    .unwrap();
    let plane = KeepInPlane::new([1.0, 1.0, 0.0], 0.5).unwrap();
    let (a, b) = plane.velocity_row([0.0; 3], 1.0).unwrap();
    let sources = [
        EnvelopeRows::from_box(&bounds).unwrap(),
        EnvelopeRows::from_box(&slew).unwrap(),
        EnvelopeRows::new(&a.data, &b.data).unwrap(),
    ];
    check(&sources);
}

#[test]
fn refuses_to_drop_the_final_plane_row() {
    with_mixed_sources(|sources| {
        assert_eq!(
            compose::<3, 8>(sources),
            Err(ComposeError::CapacityExceeded)
        );
    });
}
