use aegis_envelopes::local::Body;

const N: usize = 8;
const SCALE: f64 = 2.0;

fn dist(left: [f64; 3], right: [f64; 3]) -> f64 {
    ((left[0] - right[0]).powi(2) + (left[1] - right[1]).powi(2) + (left[2] - right[2]).powi(2))
        .sqrt()
}

fn antipode(position: [f64; 3]) -> [f64; 3] {
    [-position[0], -position[1], -position[2]]
}

fn cube_starts() -> [Body; N] {
    let mut bodies = [Body {
        id: 0,
        position: [0.0; 3],
        velocity: [0.0; 3],
        weight: 1.0,
    }; N];
    let mut slot = 0;
    for x in [-SCALE, SCALE] {
        for y in [-SCALE, SCALE] {
            for z in [-SCALE, SCALE] {
                bodies[slot] = Body {
                    id: (slot as u32) + 1,
                    position: [x, y, z],
                    velocity: [0.0; 3],
                    weight: 1.0,
                };
                slot += 1;
            }
        }
    }
    bodies
}

#[test]
fn cube_fixture_is_three_dimensional_and_antipodal() {
    let starts = cube_starts();
    assert_eq!(starts.len(), N);
    for body in starts {
        assert!(body.position.iter().any(|value| *value != 0.0));
        assert_eq!(antipode(antipode(body.position)), body.position);
        assert!(dist(body.position, antipode(body.position)) > 0.0);
        assert!(body.position[2] != 0.0);
    }
}
