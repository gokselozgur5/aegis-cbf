use aegis_envelopes::neighbor_age::{track, AgedNeighbor, Proximity, SampleAge, TimedSample};
use aegis_envelopes::neighbors::NeighborSample;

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
    let neighborhood = track::<4>(&mixed, 10.0, 2.0).unwrap();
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
}
