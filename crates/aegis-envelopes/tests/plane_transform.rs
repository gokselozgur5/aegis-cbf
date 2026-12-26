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
