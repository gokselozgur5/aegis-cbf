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

#[test]
fn mixed_envelope_matches_physical_predicates_on_grid() {
    with_mixed_sources(|sources| {
        let set = compose::<3, 9>(sources).unwrap();
        assert_eq!(set.active_rows, 9);
        assert_eq!(set.fixed, [None, Some(0.0), Some(1.0)]);
        for i in -5..=5 {
            for j in -5..=5 {
                for k in -5..=5 {
                    let u @ [x, y, z] = [i, j, k].map(|n| f64::from(n) / 2.0);
                    let physical = (-2.0..=2.0).contains(&x)
                        && (-2.0..=2.0).contains(&y)
                        && z == 1.0
                        && (-1.0..=1.0).contains(&x)
                        && (0.0..=2.0).contains(&y)
                        && (-2.0..=0.0).contains(&y)
                        && (-2.0..=2.0).contains(&z)
                        && x + y <= 0.5;
                    let rows = (0..set.active_rows).all(|r| {
                        set.a.data[r].iter().zip(u).map(|(a, u)| a * u).sum::<f64>()
                            <= set.b.data[r][0]
                    });
                    let fixed = set
                        .fixed
                        .into_iter()
                        .zip(u)
                        .all(|(v, u)| v.is_none() || v == Some(u));
                    assert_eq!(rows && fixed, physical, "input {u:?}");
                }
            }
        }
    });
}

#[test]
fn rejects_mismatched_and_nonfinite_rows() {
    assert_eq!(
        EnvelopeRows::new(&[[1.0]], &[]),
        Err(ComposeError::RowCountMismatch)
    );
    assert_eq!(
        EnvelopeRows::new(&[[1.0], [f64::NAN]], &[[0.0], [1.0]]),
        Err(ComposeError::NonFiniteRow { row: 1 })
    );
    assert_eq!(
        EnvelopeRows::new(&[[1.0]], &[[f64::INFINITY]]),
        Err(ComposeError::NonFiniteRow { row: 0 })
    );
}

#[test]
fn box_validation_checks_only_active_rows_and_fixed_values() {
    let mut bounds = BoxBounds::<1, 1>::new([2.0], [2.0]).unwrap();
    bounds.b.data[0][0] = f64::NAN;
    assert!(EnvelopeRows::from_box(&bounds).is_ok());

    bounds.active_rows = 1;
    assert_eq!(
        EnvelopeRows::from_box(&bounds),
        Err(ComposeError::NonFiniteRow { row: 0 })
    );
    bounds.active_rows = 2;
    assert_eq!(
        EnvelopeRows::from_box(&bounds),
        Err(ComposeError::InvalidActiveRows {
            active_rows: 2,
            capacity: 1,
        })
    );

    bounds.active_rows = 0;
    bounds.fixed[0] = Some(f64::NEG_INFINITY);
    assert_eq!(
        EnvelopeRows::from_box(&bounds),
        Err(ComposeError::NonFiniteFixed { axis: 0 })
    );
}

#[test]
fn merges_equal_fixed_coordinates_at_zero_capacity() {
    let bounds = BoxBounds::<1, 0>::new([2.0], [2.0]).unwrap();
    let source = EnvelopeRows::from_box(&bounds).unwrap();
    let set = compose::<1, 0>(&[source, source]).unwrap();
    assert_eq!(set.fixed, [Some(2.0)]);
    assert_eq!(set.active_rows, 0);

    let empty = compose::<1, 0>(&[]).unwrap();
    assert_eq!(empty.fixed, [None]);
    assert_eq!(empty.active_rows, 0);
}

#[test]
fn rejects_conflicting_fixed_coordinates() {
    let first = BoxBounds::<1, 0>::new([2.0], [2.0]).unwrap();
    let second = BoxBounds::<1, 0>::new([3.0], [3.0]).unwrap();
    let sources = [
        EnvelopeRows::from_box(&first).unwrap(),
        EnvelopeRows::from_box(&second).unwrap(),
    ];
    assert_eq!(
        compose::<1, 0>(&sources),
        Err(ComposeError::ConflictingFixed { axis: 0 })
    );
}
