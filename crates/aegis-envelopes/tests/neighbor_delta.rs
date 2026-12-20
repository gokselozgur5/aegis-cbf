use aegis_envelopes::neighbor_delta::{
    apply, seed, NeighborDeltaError, NeighborRow, NeighborTable,
};
use aegis_envelopes::neighbors::{NeighborError, NeighborSample};

fn sample(id: u32, x: f64) -> NeighborSample {
    NeighborSample {
        id,
        position: [x, 0.0, 0.0],
        velocity: [0.0, 0.0, 0.0],
    }
}

#[test]
fn membership_updates_keep_remaining_row_identities() {
    let first: NeighborTable<4> = seed(&[sample(5, 5.0), sample(2, 2.0)]).unwrap();
    let second = seed::<4>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.count(), 2);
    assert_eq!(first.capacity(), 4);
    assert_eq!(
        first.slot(0),
        Some(NeighborRow {
            sample: sample(2, 2.0),
            multiplier: 0.0,
        })
    );
    assert_eq!(first.slot_of(5), Some(1));
    assert_eq!(first.slot(2), None);
    assert_eq!(seed::<4>(&[]).unwrap().count(), 0);
    assert_eq!(
        seed::<0>(&[sample(2, 2.0)]),
        Err(NeighborDeltaError::Neighbor(
            NeighborError::CapacityExceeded
        ))
    );
    let mut table = first;
    table.set_multiplier(1, 1.5).unwrap();
    apply(
        &mut table,
        &[sample(1, 1.0), sample(2, 2.0), sample(5, 5.0)],
    )
    .unwrap();
    assert_eq!(table.slot_of(2), Some(0));
    assert_eq!(table.slot_of(5), Some(1));
    assert_eq!(table.slot(1).unwrap().multiplier, 1.5);
    assert_eq!(table.slot_of(1), Some(2));
    assert_eq!(table.slot(2).unwrap().multiplier, 0.0);
    assert_eq!(table.count(), 3);
}

#[test]
fn removal_and_capacity_keep_remaining_neighbor_slots() {
    let mut table = seed::<4>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    table.set_multiplier(1, 1.5).unwrap();
    apply(
        &mut table,
        &[sample(1, 1.0), sample(2, 2.0), sample(5, 5.0)],
    )
    .unwrap();
    let moved = NeighborSample {
        id: 5,
        position: [9.0, 8.0, 7.0],
        velocity: [1.0, 2.0, 3.0],
    };
    apply(&mut table, &[sample(1, 1.0), sample(2, 2.0), moved]).unwrap();
    assert_eq!(table.slot_of(5), Some(1));
    assert_eq!(table.slot(1).unwrap().sample, moved);
    assert_eq!(table.slot(1).unwrap().multiplier, 1.5);
    assert_eq!(table.slot_of(2), Some(0));
    assert_eq!(table.slot_of(1), Some(2));

    let mut pair = seed::<2>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    apply(&mut pair, &[sample(5, 5.0)]).unwrap();
    assert_eq!(pair.slot(0), None);
    assert_eq!(pair.slot_of(5), Some(1));
    assert_eq!(pair.count(), 1);

    let mut full = seed::<2>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    let before = full;
    assert_eq!(
        apply(&mut full, &[sample(2, 2.0), sample(5, 5.0), sample(7, 7.0)]),
        Err(NeighborDeltaError::Neighbor(
            NeighborError::CapacityExceeded
        ))
    );
    assert_eq!(full, before);
    apply(&mut full, &[sample(5, 5.0)]).unwrap();
    apply(&mut full, &[sample(5, 5.0), sample(7, 7.0)]).unwrap();
    assert_eq!(full.slot_of(5), Some(1));
    assert_eq!(full.slot_of(7), Some(0));
    assert_eq!(full.count(), 2);
}

#[test]
fn recycled_slots_reset_multipliers_and_keep_continuing_duals() {
    let mut pair = seed::<2>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    pair.set_multiplier(0, 3.0).unwrap();
    apply(&mut pair, &[sample(5, 5.0)]).unwrap();
    assert_eq!(pair.slot(0), None);
    assert_eq!(pair.slot_of(5), Some(1));
    apply(&mut pair, &[sample(5, 5.0), sample(7, 7.0)]).unwrap();
    assert_eq!(pair.slot_of(5), Some(1));
    assert_eq!(pair.slot_of(7), Some(0));
    assert_eq!(pair.slot(0).unwrap().sample.id, 7);
    assert_eq!(pair.slot(0).unwrap().multiplier, 0.0);
    assert_eq!(pair.count(), 2);

    let mut again = seed::<2>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    again.set_multiplier(0, 3.0).unwrap();
    apply(&mut again, &[sample(5, 5.0)]).unwrap();
    apply(&mut again, &[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    assert_eq!(again.slot_of(2), Some(0));
    assert_eq!(again.slot(0).unwrap().multiplier, 0.0);
    assert_eq!(again.slot_of(5), Some(1));

    let mut table = seed::<4>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    table.set_multiplier(1, 1.5).unwrap();
    apply(
        &mut table,
        &[sample(1, 1.0), sample(2, 2.0), sample(5, 5.0)],
    )
    .unwrap();
    let moved = NeighborSample {
        id: 5,
        position: [4.0, 5.0, 6.0],
        velocity: [0.5, 0.0, 0.0],
    };
    apply(&mut table, &[sample(1, 1.0), sample(2, 2.0), moved]).unwrap();
    assert_eq!(table.slot_of(5), Some(1));
    assert_eq!(table.slot(1).unwrap().multiplier, 1.5);
    assert_eq!(table.slot_of(2), Some(0));
}

#[test]
fn sample_errors_match_assemble_and_leave_apply_unchanged() {
    let duplicate = [sample(2, 2.0), sample(5, 5.0), sample(2, 9.0)];
    let dup_err = Err(NeighborDeltaError::Neighbor(
        NeighborError::DuplicateIdentity { id: 2 },
    ));
    assert_eq!(seed::<4>(&duplicate), dup_err);
    let nan = NeighborSample {
        id: 3,
        position: [f64::NAN, 0.0, 0.0],
        velocity: [f64::NEG_INFINITY, 0.0, 0.0],
    };
    let nan_err = Err(NeighborDeltaError::Neighbor(
        NeighborError::NonFiniteInput { id: 3 },
    ));
    assert_eq!(seed::<2>(&[nan]), nan_err);
    let inf = NeighborSample {
        id: 4,
        position: [f64::INFINITY, 0.0, 0.0],
        velocity: [0.0, 0.0, 0.0],
    };
    assert_eq!(
        seed::<2>(&[inf]),
        Err(NeighborDeltaError::Neighbor(
            NeighborError::NonFiniteInput { id: 4 }
        ))
    );

    let mut table = seed::<2>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    table.set_multiplier(0, 1.5).unwrap();
    let before = table;
    assert_eq!(
        apply(&mut table, &duplicate),
        Err(NeighborDeltaError::Neighbor(
            NeighborError::CapacityExceeded
        ))
    );
    assert_eq!(table, before);
    assert_eq!(
        apply(&mut table, &[nan]),
        Err(NeighborDeltaError::Neighbor(
            NeighborError::NonFiniteInput { id: 3 }
        ))
    );
    assert_eq!(table, before);
}

#[test]
fn multiplier_writes_reject_empty_nonfinite_and_negative_values() {
    let mut wide = seed::<4>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    let wide_before = wide;
    let duplicate = [sample(2, 2.0), sample(5, 5.0), sample(2, 9.0)];
    assert_eq!(
        apply(&mut wide, &duplicate),
        Err(NeighborDeltaError::Neighbor(
            NeighborError::DuplicateIdentity { id: 2 }
        ))
    );
    assert_eq!(wide, wide_before);

    let mut table = seed::<2>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    assert_eq!(table.set_multiplier(0, 0.0), Ok(()));
    assert_eq!(table.set_multiplier(0, 1.5), Ok(()));
    assert_eq!(table.slot(0).unwrap().multiplier, 1.5);
    assert_eq!(
        table.set_multiplier(0, f64::NAN),
        Err(NeighborDeltaError::NonFiniteMultiplier { index: 0 })
    );
    assert_eq!(
        table.set_multiplier(0, f64::INFINITY),
        Err(NeighborDeltaError::NonFiniteMultiplier { index: 0 })
    );
    assert_eq!(
        table.set_multiplier(0, -1.0),
        Err(NeighborDeltaError::NegativeMultiplier { index: 0 })
    );
    assert_eq!(table.slot(0).unwrap().multiplier, 1.5);
    apply(&mut table, &[sample(5, 5.0)]).unwrap();
    assert_eq!(
        table.set_multiplier(0, 1.0),
        Err(NeighborDeltaError::EmptySlot { index: 0 })
    );
    assert_eq!(
        table.set_multiplier(2, 1.0),
        Err(NeighborDeltaError::EmptySlot { index: 2 })
    );
    assert_eq!(table.slot(2), None);
}
