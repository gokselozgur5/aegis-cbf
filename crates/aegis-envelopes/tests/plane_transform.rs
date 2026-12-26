use aegis_envelopes::planes::{KeepInPlane, PlaneError};

// A quarter turn about z that maps x to y.
const QUARTER_TURN: [[f64; 3]; 3] = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];

#[test]
fn rotation_and_translation_move_the_offset() {
    let plane = KeepInPlane::new([1.0, 0.0, 0.0], 2.0).unwrap();
    let moved = plane.transform(QUARTER_TURN, [0.0, 3.0, 0.0]).unwrap();

    assert_eq!(moved, KeepInPlane::new([0.0, 1.0, 0.0], 5.0).unwrap());
    assert_eq!(plane.signed_margin([1.0, 0.0, 0.0]), Ok(1.0));
    assert_eq!(moved.signed_margin([0.0, 4.0, 0.0]), Ok(1.0));
    assert_eq!(moved.signed_margin([0.0, 5.0, 0.0]), Ok(0.0));
    assert_eq!(moved.signed_margin([0.0, 6.0, 0.0]), Ok(-1.0));
}

#[test]
fn rejects_nonfinite_input() {
    let plane = KeepInPlane::new([1.0, 0.0, 0.0], 2.0).unwrap();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let nonfinite = Err(PlaneError::NonFiniteTransform);
        assert_eq!(plane.transform(QUARTER_TURN, [0.0, bad, 0.0]), nonfinite);
        let mut matrix = QUARTER_TURN;
        matrix[2][2] = bad;
        assert_eq!(plane.transform(matrix, [0.0; 3]), nonfinite);
    }
}

#[test]
fn rejects_matrices_that_are_not_rotations() {
    let plane = KeepInPlane::new([1.0, 0.0, 0.0], 2.0).unwrap();
    for (row, column, value) in [(2, 2, -1.0), (2, 2, 0.5), (2, 0, 0.5), (0, 0, 1e200)] {
        let mut matrix = QUARTER_TURN;
        matrix[row][column] = value;
        let result = plane.transform(matrix, [0.0; 3]);
        assert_eq!(result, Err(PlaneError::NotRotation));
    }
}

#[test]
fn rotated_convex_region_keeps_every_sign() {
    // A yaw with cosine 0.6 and sine 0.8, followed by a shift.
    let yaw = [[0.6, -0.8, 0.0], [0.8, 0.6, 0.0], [0.0, 0.0, 1.0]];
    let shift = [2.0, -3.0, 0.5];
    // Faces of the box from -5 to 10 on every axis.
    for (axis, side, offset) in [0, 1, 2]
        .iter()
        .flat_map(|&a| [(a, 1.0, 10.0), (a, -1.0, 5.0)])
    {
        let mut normal = [0.0; 3];
        normal[axis] = side;
        let plane = KeepInPlane::new(normal, offset).unwrap();
        let moved = plane.transform(yaw, shift).unwrap();
        for point in [[0.0, 0.0, 0.0], [20.0, 20.0, 20.0], [-20.0, -20.0, -20.0]] {
            let mapped = [0, 1, 2].map(|i| {
                let row: [f64; 3] = yaw[i];
                row[0] * point[0] + row[1] * point[1] + row[2] * point[2] + shift[i]
            });
            let before = plane.signed_margin(point).unwrap();
            let after = moved.signed_margin(mapped).unwrap();
            assert_eq!(before > 0.0, after > 0.0);
            assert_eq!(before < 0.0, after < 0.0);
        }
    }
}

#[test]
fn rejects_transforms_that_lose_the_offset() {
    let plane = KeepInPlane::new([1.0, 1.0, 0.0], f64::MAX).unwrap();
    let unrepresentable = Err(PlaneError::UnrepresentablePlane);
    let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for shift in [f64::MAX, f64::MAX / 2.0] {
        assert_eq!(
            plane.transform(identity, [shift, 0.0, 0.0]),
            unrepresentable
        );
    }
    let tiny = f64::from_bits(1);
    let small = KeepInPlane::new([1.0, 0.5, 0.0], 1.0).unwrap();
    assert_eq!(small.transform(identity, [0.0, tiny, 0.0]), unrepresentable);
}
