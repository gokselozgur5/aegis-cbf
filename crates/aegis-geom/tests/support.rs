use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn dot(left: ColVec<3>, right: ColVec<3>) -> f64 {
    left.data[0][0] * right.data[0][0]
        + left.data[1][0] * right.data[1][0]
        + left.data[2][0] * right.data[2][0]
}

fn sphere_extreme(center: ColVec<3>, radius: f64, direction: ColVec<3>) -> ColVec<3> {
    let length = dot(direction, direction).sqrt();
    vec3(
        center.data[0][0] + radius * direction.data[0][0] / length,
        center.data[1][0] + radius * direction.data[1][0] / length,
        center.data[2][0] + radius * direction.data[2][0] / length,
    )
}
