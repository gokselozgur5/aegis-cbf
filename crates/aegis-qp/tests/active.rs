use aegis_linalg::Mat;
use aegis_qp::QpProblem;

#[test]
fn rounded_blocking_step_stays_feasible() {
    let problem = QpProblem {
        h: Mat { data: [[1.0]] },
        c: Mat { data: [[-11.0]] },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[0.1]] },
        active_rows: 1,
    };
    let solution = problem.solve_active_set(0, 2).unwrap();
    assert!(solution.primal.data[0][0] <= 0.1);
    assert!((solution.primal.data[0][0] - 0.1).abs() < 1e-14);
    assert!((solution.multipliers.data[0][0] - 10.9).abs() < 1e-14);
}
