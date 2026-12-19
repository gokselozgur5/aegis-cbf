use aegis_linalg::{AegisError, Mat};

#[test]
fn transposes_rectangular_matrices() {
    let matrix = Mat {
        data: [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]],
    };
    assert_eq!(
        matrix.transpose(),
        Ok(Mat {
            data: [[1.0, 4.0], [2.0, 5.0], [3.0, 6.0]],
        })
    );
    assert_eq!(
        Mat { data: [[f64::NAN]] }.transpose(),
        Err(AegisError::NonFiniteInput)
    );
}
