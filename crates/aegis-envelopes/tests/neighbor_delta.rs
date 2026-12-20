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
