use aegis_envelopes::local::{advance, decide, snapshot, Body, LocalConfig};

#[test]
fn relabeling_preserves_each_physical_step() {
    let order = [0, 1, 2, 3, 4, 5, 6, 7];
    let mut bodies = order.map(|index| Body {
        id: index as u32,
        position: match index {
            0 => [0.0, 0.0, 0.0],
            1 => [1.0, 0.0, 0.0],
            2 => [1.0, 1.0, 0.0],
            other => [4.0 + other as f64, other as f64, -(other as f64)],
        },
        velocity: [0.0; 3],
        weight: 1.0,
    });
    bodies[0].velocity = [0.75, 0.25, 0.0];
    let relabeled = bodies.map(|body| Body {
        id: 7 - body.id,
        ..body
    });
    let config = LocalConfig {
        radius: 0.5,
        alpha: 1.0,
        dt: 0.125,
        lower: [-1.0; 3],
        upper: [1.0; 3],
        max_iter: 32,
    };
    let mut states = [bodies, relabeled].map(|bodies| snapshot::<8>(&bodies).unwrap());
    let trace = |body: Body| [body.position, body.velocity].into_iter().flatten();
    for step in 0..8 {
        states = states.map(|state| {
            let decisions = decide::<8, 13>(&state, &order, config).unwrap();
            advance(&state, &decisions, config.dt).expect("feasible physical step")
        });
        if step == 0 {
            // The tied rows x <= 3/16 and x + y <= 7/16 meet at (3/16, 1/4).
            assert_eq!(states[0].body(0).unwrap().velocity, [3.0 / 16.0, 0.25, 0.0]);
        }
        for index in order {
            let left = states[0].body(index).unwrap();
            let right = states[1].body(7 - index).unwrap();
            let equal = trace(left)
                .zip(trace(right))
                .all(|(a, b)| (a - b).abs() <= 1e-12);
            assert!(equal, "step {step}, body {index}: {left:?} vs {right:?}");
        }
    }
}
