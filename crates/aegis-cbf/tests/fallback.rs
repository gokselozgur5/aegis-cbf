use aegis_cbf::fallback::{BrakingFilter, FilterOutcome};
use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;

fn vector<const N: usize>(values: [f64; N]) -> ColVec<N> {
    Mat {
        data: values.map(|value| [value]),
    }
}

const BRAKING: ColVec<2> = Mat {
    data: [[-1.0], [0.5]],
};

fn filter() -> BrakingFilter<2> {
    BrakingFilter::new(vector([-1.0, -3.0]), vector([2.0, 0.5]), BRAKING).unwrap()
}

fn toy_problem() -> QpProblem<2, 6> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: vector([4.0, -4.0]),
        a: Mat {
            data: [[0.0; 2]; 6],
        },
        b: vector([0.0; 6]),
        active_rows: 0,
    }
}

fn assert_bounded_optimum(outcome: FilterOutcome<2>) {
    let FilterOutcome::Optimal(control) = outcome else {
        panic!("expected a checked optimum, got {outcome:?}");
    };
    let [[first], [second]] = control.data;
    assert!((-1.0..=-1.0 + 1e-7).contains(&first));
    assert!((0.5 - 1e-7..=0.5).contains(&second));
}

#[test]
fn solves_with_asymmetric_actuator_limits() {
    assert_bounded_optimum(filter().filter(&vector([0.0]), toy_problem(), 8, 16));
}
