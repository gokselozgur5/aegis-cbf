//! Distance error of a GJK query accepted after it stops improving.

use aegis_geom::{gjk_distance, gjk_distance_bound, DistanceBound, GjkOutcome, OrientedBox};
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

/// Slightly turned unit box whose lowest vertex is 10.0 from the unit box.
fn nearly_parallel_box() -> OrientedBox {
    let mut right = unit_box();
    right.axes.data = [
        [
            0.999_999_999_999_999_8,
            1.014_933_831_297_709_6e-8,
            -1.764_798_728_407_695e-8,
        ],
        [
            -1.014_933_962_198_009_6e-8,
            0.999_999_999_999_997_1,
            -7.532_509_340_970_448e-8,
        ],
        [
            1.764_798_653_127_068e-8,
            7.532_509_358_608_016e-8,
            0.999_999_999_999_997,
        ],
    ];
    right.center = vec3(11.000_000_013_898_664, 0.0, 0.0);
    right
}

fn distance(left: &OrientedBox, right: &OrientedBox) -> f64 {
    match gjk_distance(left, right, 64).unwrap() {
        GjkOutcome::Separated { distance, .. } => distance,
        other => panic!("expected a separated result, got {other:?}"),
    }
}

#[test]
fn stalled_query_exceeds_the_true_distance_by_at_most_1e_9_of_it() {
    let excess = distance(&unit_box(), &nearly_parallel_box()) - 10.0;
    assert!(excess > 1e-9 && excess <= 1e-9 * 10.0, "excess {excess:e}");
}

#[test]
fn swapped_query_and_bound_hold_the_true_distance() {
    let (near, far) = (unit_box(), nearly_parallel_box());
    let swapped = distance(&far, &near);
    assert!((swapped - 10.0).abs() <= 1e-12, "distance {swapped}");
    match gjk_distance_bound(&near, &far, 64).unwrap() {
        DistanceBound::Separated { lower, upper, .. } => {
            assert!(lower <= 10.0 && 10.0 <= upper, "{lower} {upper}");
            assert!(upper - lower <= 1e-7, "{lower} {upper}");
        }
        other => panic!("expected a separated bound, got {other:?}"),
    }
}
