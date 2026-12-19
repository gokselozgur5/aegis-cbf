use aegis_envelopes::boxbounds::{BoxBounds, BoxBoundsError};
use aegis_linalg::Mat;

#[test]
fn asymmetric_rows_match_independent_limits() {
    let lower = [-3.0, 2.0];
    let upper = [-1.0, 7.0];
    let bounds = BoxBounds::<2, 4>::new(lower, upper).unwrap();

    assert_eq!(bounds.active_rows, 4);
    assert_eq!(bounds.fixed, [None, None]);
    for u in [
        [-3.0, 2.0],
        [-1.0, 7.0],
        [-4.0, 4.0],
        [0.0, 4.0],
        [-2.0, 1.0],
        [-2.0, 8.0],
    ] {
        let evaluated = bounds
            .a
            .matmul(&Mat {
                data: [[u[0]], [u[1]]],
            })
            .unwrap();
        for (axis, &value) in u.iter().enumerate() {
            let row = 2 * axis;
            assert_eq!(
                evaluated.data[row][0] <= bounds.b.data[row][0],
                lower[axis] <= value
            );
            assert_eq!(
                evaluated.data[row + 1][0] <= bounds.b.data[row + 1][0],
                value <= upper[axis]
            );
        }
    }
}

#[test]
fn fixed_axes_are_equalities_in_original_coordinates() {
    let bounds = BoxBounds::<3, 2>::new([2.0, -4.0, -0.0], [2.0, 5.0, 0.0]).unwrap();

    assert_eq!(bounds.active_rows, 2);
    assert_eq!(bounds.fixed, [Some(2.0), None, Some(0.0)]);
    assert_eq!(bounds.a.data, [[0.0, -1.0, 0.0], [0.0, 1.0, 0.0]]);
    assert_eq!(bounds.b.data, [[4.0], [5.0]]);
}
