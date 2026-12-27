//! Supported minimum gap of the GJK distance query for rotated unit boxes.

use aegis_geom::OrientedBox;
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

/// Unit box turned by `angle` about the unit vector `axis`.
fn turned_box(axis: [f64; 3], angle: f64) -> OrientedBox {
    let [x, y, z] = axis;
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    let mut turned = unit_box();
    turned.axes.data = [
        [c + x * x * t, x * y * t - z * s, x * z * t + y * s],
        [y * x * t + z * s, c + y * y * t, y * z * t - x * s],
        [z * x * t - y * s, z * y * t + x * s, c + z * z * t],
    ];
    turned
}

#[test]
fn a_quarter_turn_about_z_maps_x_onto_y() {
    let axes = turned_box([0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2)
        .axes
        .data;
    assert!((axes[1][0] - 1.0).abs() < 1e-15 && axes[0][0].abs() < 1e-15);
}
