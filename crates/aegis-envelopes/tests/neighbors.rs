use aegis_envelopes::neighbors::{assemble, NeighborSample};

fn sample(id: u32, x: f64) -> NeighborSample {
    NeighborSample {
        id,
        position: [x, 0.0, 0.0],
        velocity: [0.0, 0.0, 0.0],
    }
}

#[test]
fn row_order_is_stable_under_input_permutations() {
    let ordered = [sample(2, 2.0), sample(5, 5.0), sample(7, 7.0)];
    let permutations = [
        [sample(2, 2.0), sample(5, 5.0), sample(7, 7.0)],
        [sample(2, 2.0), sample(7, 7.0), sample(5, 5.0)],
        [sample(5, 5.0), sample(2, 2.0), sample(7, 7.0)],
        [sample(5, 5.0), sample(7, 7.0), sample(2, 2.0)],
        [sample(7, 7.0), sample(2, 2.0), sample(5, 5.0)],
        [sample(7, 7.0), sample(5, 5.0), sample(2, 2.0)],
    ];
    for input in permutations {
        let set = assemble::<4>(&input).unwrap();
        assert_eq!(set.count(), 3);
        assert_eq!(
            [set.row(0), set.row(1), set.row(2)],
            [Some(ordered[0]), Some(ordered[1]), Some(ordered[2])]
        );
        assert_eq!(set.row(3), None);
    }
}
