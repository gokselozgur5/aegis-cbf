use aegis_envelopes::local::{advance, decide, snapshot, Body, DecisionStatus, LocalConfig};

#[test]
fn reversing_labels_preserves_the_physical_trace() {
    let order = [0, 1, 2, 3, 4, 5, 6, 7];
    let mut positions = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [5.0, 2.0, 3.0],
        [-4.0, 3.0, 1.0],
        [2.0, 6.0, -3.0],
        [-5.0, -2.0, 4.0],
        [3.0, -6.0, -2.0],
    ];
    let config = LocalConfig {
        radius: 0.5,
        alpha: 1.0,
        dt: 0.125,
        lower: [-1.0; 3],
        upper: [1.0; 3],
        max_iter: 32,
    };
    for (diagonal, nominal_y, expected) in [
        ([1.0, 1.0, 0.0], 0.25, [0.1875, 0.25, 0.0]),
        ([0.5, 1.5, 0.0], 0.625, [0.09375, 0.34375, 0.0]),
    ] {
        positions[2] = diagonal;
        let trace = |labels: [usize; 8]| {
            let bodies = order.map(|index| Body {
                id: labels[index] as u32,
                position: positions[index],
                velocity: if index == 0 {
                    [0.75, nominal_y, 0.0]
                } else {
                    [0.0; 3]
                },
                weight: 1.0,
            });
            let initial = snapshot::<8>(&bodies).unwrap();
            let decisions = decide::<8, 13>(&initial, &order, config).unwrap();
            let next = advance(&initial, &decisions, config.dt).unwrap();
            labels
                .map(|slot| (decisions.decision(slot).unwrap(), next.body(slot).unwrap()))
                .map(|(decision, body)| (decision.status, body.velocity, body.position))
        };
        let original = trace(order);
        // The x-only row projects first, even when its x coefficient is larger.
        assert_eq!(original[0].0, DecisionStatus::Feasible);
        assert_eq!(original[0].1, expected);
        let reversed = trace(order.map(|index| 7 - index));
        assert_eq!(original, reversed, "nominal y={nominal_y}");
    }
}
