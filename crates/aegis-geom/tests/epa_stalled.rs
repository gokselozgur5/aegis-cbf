use aegis_geom::{epa_penetration, EpaOutcome, EpaStop, OrientedBox, Sphere};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

#[test]
fn refused_expansion_near_convergence_keeps_the_depth_between_the_bounds() {
    let left = Sphere {
        center: vec3(0.0, 0.0, 0.0),
        radius: 0.5,
    };
    let right = OrientedBox {
        center: vec3(1.25, 1.0, 1.0),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [1.0; 3],
    };
    let outcome = epa_penetration::<64, 124, _, _>(&left, &right, 64);
    let Ok(EpaOutcome::Unresolved {
        stop,
        lower,
        upper,
        normal,
    }) = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(stop, EpaStop::Stalled);
    assert!(lower <= 0.25 && 0.25 <= upper, "{lower} {upper}");
    assert!(upper - lower < 1e-7, "{lower} {upper}");
    for ([got], want) in normal.data.iter().zip([1.0, 0.0, 0.0]) {
        assert!((got - want).abs() < 1e-3, "{normal:?}");
    }
}
