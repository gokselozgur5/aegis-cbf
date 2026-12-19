use aegis_linalg::{AegisError, ColVec, Mat};
use core::mem::size_of;

#[test]
fn matrix_preserves_rows() {
    let matrix = Mat::<2, 3> {
        data: [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]],
    };
    assert_eq!(matrix.data[0], [1.0, 2.0, 3.0]);
    assert_eq!(matrix.data[1], [4.0, 5.0, 6.0]);
    assert_eq!(size_of::<Mat<2, 3>>(), 6 * size_of::<f64>());
}

#[test]
fn column_vector_is_a_single_column_matrix() {
    let column: ColVec<2> = Mat {
        data: [[1.0], [2.0]],
    };
    let matrix: Mat<2, 1> = column;
    assert_eq!(matrix.data, [[1.0], [2.0]]);
    assert_eq!(size_of::<ColVec<2>>(), 2 * size_of::<f64>());
}

#[test]
fn consumer_can_distinguish_error_categories() {
    use AegisError::{IterationLimitReached, PrimalInfeasible};
    assert_ne!(PrimalInfeasible, IterationLimitReached);
}
