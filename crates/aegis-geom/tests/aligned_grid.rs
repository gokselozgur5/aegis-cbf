//! Safe side of the distance query for spheres on round positions.

use aegis_geom::{gjk_distance, GjkOutcome, OrientedBox, Sphere};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn unit_box() -> OrientedBox {
    OrientedBox {
        center: vec3(0.0, 0.0, 0.0),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5; 3],
    }
}

/// Squared distance from a point to the unit box, exact on the grid.
fn away_sq(point: [f64; 3]) -> f64 {
    let away = point.map(|c| (c.abs() - 0.5).max(0.0));
    away.iter().map(|a| a * a).sum()
}

#[test]
fn round_position_spheres_stay_on_the_safe_side() {
    let cube = unit_box();
    let steps = || (-8..=8).map(|n| 0.25 * f64::from(n));
    // Unresolved pairs that are apart, box first and sphere first.
    let mut unresolved = [0_usize; 2];
    for radius in [0.25, 0.5, 1.0] {
        for (x, y, z) in
            steps().flat_map(|x| steps().flat_map(move |y| steps().map(move |z| (x, y, z))))
        {
            let center = vec3(x, y, z);
            let ball = Sphere { center, radius };
            let reference = away_sq([x, y, z]);
            for (order, result) in [
                ("box first", gjk_distance(&cube, &ball, 64)),
                ("sphere first", gjk_distance(&ball, &cube, 64)),
            ] {
                let input = format!("radius {radius}, center ({x}, {y}, {z}), {order}");
                let outcome = result.unwrap_or_else(|error| panic!("{input}: {error:?}"));
                if reference <= radius * radius {
                    let separated = matches!(outcome, GjkOutcome::Separated { .. });
                    assert!(!separated, "{input}: {outcome:?}");
                }
                if reference < radius * radius {
                    let touching = matches!(outcome, GjkOutcome::Touching { .. });
                    assert!(touching, "{input}: {outcome:?}");
                }
                if reference <= radius * radius {
                    continue;
                }
                match outcome {
                    GjkOutcome::Touching { .. } => panic!("{input}: {outcome:?}"),
                    GjkOutcome::Separated { distance, .. } => {
                        let exact = reference.sqrt() - radius;
                        assert!(
                            distance - exact <= 1e-9 * distance + 1e-12
                                && exact - distance <= 1e-12,
                            "{input}: distance {distance}, exact {exact}"
                        );
                    }
                    GjkOutcome::Unresolved(_) => {
                        unresolved[usize::from(order == "sphere first")] += 1;
                    }
                }
            }
        }
    }
    let [box_first, sphere_first] = unresolved;
    println!("unresolved apart: box first {box_first}, sphere first {sphere_first}");
    assert!(
        box_first <= 700 && sphere_first <= 700,
        "unresolved apart: box first {box_first}, sphere first {sphere_first}"
    );
}
