use aegis_envelopes::neighbor_age::{
    track, AgeNeighborhood, AgedNeighbor, NeighborAgeError, Proximity, SampleAge, TimedSample,
};
use aegis_envelopes::neighbor_delta::seed;
use aegis_envelopes::neighbors::{NeighborError, NeighborSample};

fn sample(id: u32, x: f64) -> NeighborSample {
    NeighborSample {
        id,
        position: [x, 0.0, 0.0],
        velocity: [0.0, 0.0, 0.0],
    }
}

fn timed(id: u32, x: f64, timestamp: f64) -> TimedSample {
    TimedSample {
        sample: sample(id, x),
        timestamp,
    }
}

fn aged(id: u32, x: f64, timestamp: f64, age: SampleAge) -> AgedNeighbor {
    AgedNeighbor {
        sample: sample(id, x),
        timestamp,
        age,
    }
}

#[test]
fn fresh_expired_and_future_timestamps_fill_a_fixed_neighborhood() {
    let mixed = [timed(2, 2.0, 10.0), timed(5, 5.0, 7.0), timed(7, 7.0, 11.0)];
    let neighborhood: AgeNeighborhood<4> = track(&mixed, 10.0, 2.0).unwrap();
    assert_eq!(neighborhood.capacity(), 4);
    assert_eq!(neighborhood.count(), 3);
    assert_eq!(
        neighborhood.row(0),
        Some(aged(2, 2.0, 10.0, SampleAge::Fresh))
    );
    assert_eq!(
        neighborhood.row(1),
        Some(aged(5, 5.0, 7.0, SampleAge::Expired))
    );
    assert_eq!(
        neighborhood.row(2),
        Some(aged(7, 7.0, 11.0, SampleAge::Future))
    );
    assert_eq!(neighborhood.row(3), None);
    assert_eq!(neighborhood.proximity(), Proximity::Unknown);
    assert!(!neighborhood.clear_space());

    let expected = neighborhood;
    let permutations = [
        [timed(2, 2.0, 10.0), timed(7, 7.0, 11.0), timed(5, 5.0, 7.0)],
        [timed(5, 5.0, 7.0), timed(2, 2.0, 10.0), timed(7, 7.0, 11.0)],
        [timed(7, 7.0, 11.0), timed(5, 5.0, 7.0), timed(2, 2.0, 10.0)],
    ];
    for input in permutations {
        assert_eq!(track::<4>(&input, 10.0, 2.0).unwrap(), expected);
    }

    let boundary = track::<4>(&[timed(2, 2.0, 8.0)], 10.0, 2.0).unwrap();
    assert_eq!(boundary.row(0).unwrap().age, SampleAge::Fresh);

    let fresh = track::<4>(&[timed(2, 2.0, 10.0), timed(5, 5.0, 10.0)], 10.0, 2.0).unwrap();
    assert_eq!(fresh.count(), 2);
    assert_eq!(fresh.proximity(), Proximity::Known);
    assert!(!fresh.clear_space());

    let empty = track::<4>(&[], 10.0, 2.0).unwrap();
    assert_eq!(empty.count(), 0);
    assert_eq!(empty.proximity(), Proximity::Known);
    assert!(empty.clear_space());
}

#[test]
fn capacity_counts_every_supplied_timed_sample() {
    let stale_mix = [timed(2, 2.0, 7.0), timed(5, 5.0, 11.0), timed(7, 7.0, 10.0)];
    assert_eq!(
        track::<2>(&stale_mix, 10.0, 2.0),
        Err(NeighborAgeError::Neighbor(NeighborError::CapacityExceeded))
    );
    assert_eq!(
        track::<0>(&[timed(2, 2.0, 10.0)], 10.0, 2.0),
        Err(NeighborAgeError::Neighbor(NeighborError::CapacityExceeded))
    );
    let four = [
        timed(1, 1.0, 10.0),
        timed(2, 2.0, 7.0),
        timed(3, 3.0, 11.0),
        timed(4, 4.0, 8.0),
    ];
    assert_eq!(track::<4>(&four, 10.0, 2.0).unwrap().count(), 4);
    let five = [
        timed(1, 1.0, 10.0),
        timed(2, 2.0, 7.0),
        timed(3, 3.0, 11.0),
        timed(4, 4.0, 8.0),
        timed(5, 5.0, 10.0),
    ];
    assert_eq!(
        track::<4>(&five, 10.0, 2.0),
        Err(NeighborAgeError::Neighbor(NeighborError::CapacityExceeded))
    );
}

#[test]
fn track_rejects_duplicate_and_nonfinite_neighbor_samples() {
    let duplicate = [timed(2, 2.0, 10.0), timed(5, 5.0, 10.0), timed(2, 9.0, 7.0)];
    assert_eq!(
        track::<4>(&duplicate, 10.0, 2.0),
        Err(NeighborAgeError::Neighbor(
            NeighborError::DuplicateIdentity { id: 2 }
        ))
    );
    for axis in 0..3 {
        let mut nan_position = timed(3, 3.0, 10.0);
        nan_position.sample.position[axis] = f64::NAN;
        assert_eq!(
            track::<2>(&[nan_position], 10.0, 2.0),
            Err(NeighborAgeError::Neighbor(NeighborError::NonFiniteInput {
                id: 3
            }))
        );
        let mut inf_velocity = timed(3, 3.0, f64::NAN);
        inf_velocity.sample.velocity[axis] = f64::NEG_INFINITY;
        assert_eq!(
            track::<2>(&[inf_velocity], 10.0, 2.0),
            Err(NeighborAgeError::Neighbor(NeighborError::NonFiniteInput {
                id: 3
            }))
        );
    }
    let overflow_duplicate = [
        timed(2, 2.0, 10.0),
        timed(5, 5.0, 10.0),
        timed(2, 9.0, 10.0),
    ];
    assert_eq!(
        track::<2>(&overflow_duplicate, 10.0, 2.0),
        Err(NeighborAgeError::Neighbor(NeighborError::CapacityExceeded))
    );
}

#[test]
fn track_rejects_nonfinite_clocks_and_timestamps() {
    let one = [timed(2, 2.0, 10.0)];
    for now in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            track::<2>(&one, now, 2.0),
            Err(NeighborAgeError::NonFiniteNow)
        );
    }
    for max_age in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        assert_eq!(
            track::<2>(&one, 10.0, max_age),
            Err(NeighborAgeError::InvalidMaxAge)
        );
    }
    for timestamp in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            track::<2>(&[timed(2, 2.0, timestamp)], 10.0, 2.0),
            Err(NeighborAgeError::NonFiniteTimestamp { id: 2 })
        );
    }
    let overflow = [
        timed(2, 2.0, 10.0),
        timed(5, 5.0, 10.0),
        timed(7, 7.0, 10.0),
    ];
    assert_eq!(
        track::<2>(&overflow, f64::NAN, 2.0),
        Err(NeighborAgeError::NonFiniteNow)
    );
}

#[test]
fn zero_max_age_keeps_equal_timestamps_fresh() {
    let one = [timed(2, 2.0, 10.0)];
    let mut inf_position = timed(4, 4.0, 10.0);
    inf_position.sample.position[0] = f64::INFINITY;
    assert_eq!(
        track::<2>(&[inf_position], 10.0, 2.0),
        Err(NeighborAgeError::Neighbor(NeighborError::NonFiniteInput {
            id: 4
        }))
    );
    assert_eq!(
        track::<2>(&one, 10.0, 0.0).unwrap().row(0).unwrap().age,
        SampleAge::Fresh
    );
    assert_eq!(
        track::<2>(&[timed(2, 2.0, 9.0)], 10.0, 0.0)
            .unwrap()
            .row(0)
            .unwrap()
            .age,
        SampleAge::Expired
    );
    assert_eq!(
        track::<2>(&one, 10.0, -0.0).unwrap().row(0).unwrap().age,
        SampleAge::Fresh
    );
}

#[test]
fn stale_neighborhood_keeps_unknown_proximity_and_is_not_clear() {
    let stale = [timed(2, 2.0, 7.0), timed(5, 5.0, 11.0)];
    let neighborhood = track::<4>(&stale, 10.0, 2.0).unwrap();
    assert_eq!(neighborhood.count(), 2);
    assert_eq!(
        neighborhood.row(0),
        Some(aged(2, 2.0, 7.0, SampleAge::Expired))
    );
    assert_eq!(
        neighborhood.row(1),
        Some(aged(5, 5.0, 11.0, SampleAge::Future))
    );
    assert_eq!(neighborhood.proximity(), Proximity::Unknown);
    assert!(!neighborhood.clear_space());
    assert_eq!(
        neighborhood.row(0).unwrap().sample.position,
        [2.0, 0.0, 0.0]
    );
}

#[test]
fn classification_does_not_vacate_neighbor_table_slots() {
    let mut table = seed::<4>(&[sample(2, 2.0), sample(5, 5.0)]).unwrap();
    table.set_multiplier(1, 1.5).unwrap();
    let timed_rows = [timed(2, 2.0, 7.0), timed(5, 5.0, 10.0)];
    let neighborhood = track::<4>(&timed_rows, 10.0, 2.0).unwrap();
    assert_eq!(table.slot_of(2), Some(0));
    assert_eq!(table.slot_of(5), Some(1));
    assert_eq!(table.slot(1).unwrap().multiplier, 1.5);
    assert_eq!(
        neighborhood.row(0),
        Some(aged(2, 2.0, 7.0, SampleAge::Expired))
    );
    assert_eq!(neighborhood.proximity(), Proximity::Unknown);
    assert!(!neighborhood.clear_space());
}
