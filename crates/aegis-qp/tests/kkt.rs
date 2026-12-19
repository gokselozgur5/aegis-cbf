use aegis_linalg::{AegisError, ColVec, Mat};
use aegis_qp::{KktResiduals, QpProblem};

fn scalar(value: f64) -> ColVec<1> {
    Mat { data: [[value]] }
}

fn problem() -> QpProblem<1, 1> {
    QpProblem {
        h: scalar(2.0),
        c: scalar(-4.0),
        a: scalar(1.0),
        b: scalar(1.0),
        active_rows: 1,
    }
}

const OPTIMUM: KktResiduals = KktResiduals {
    stationarity: 0.0,
    primal_violation: 0.0,
    min_multiplier: 2.0,
    complementarity: 0.0,
};

#[test]
fn accepts_the_constrained_optimum() {
    let residuals = problem().kkt_residuals(&scalar(1.0), &scalar(2.0)).unwrap();
    assert_eq!(residuals, OPTIMUM);
    assert!(residuals.passes());
}

#[test]
fn detects_stationary_but_infeasible_candidate() {
    let residuals = problem().kkt_residuals(&scalar(2.0), &scalar(0.0)).unwrap();
    assert_eq!(
        residuals,
        KktResiduals {
            primal_violation: 1.0,
            min_multiplier: 0.0,
            ..OPTIMUM
        }
    );
    assert!(!residuals.passes());
}

#[test]
fn detects_each_remaining_residual_independently() {
    let mut shifted_cost = problem();
    shifted_cost.c = scalar(-5.0);
    let mut negative_dual = problem();
    negative_dual.c = scalar(-1.0);
    let mut slack = problem();
    slack.b = scalar(2.0);

    for (qp, dual, expected) in [
        (
            shifted_cost,
            2.0,
            KktResiduals {
                stationarity: 1.0,
                ..OPTIMUM
            },
        ),
        (
            negative_dual,
            -1.0,
            KktResiduals {
                min_multiplier: -1.0,
                ..OPTIMUM
            },
        ),
        (
            slack,
            2.0,
            KktResiduals {
                complementarity: 2.0,
                ..OPTIMUM
            },
        ),
    ] {
        let residuals = qp.kkt_residuals(&scalar(1.0), &scalar(dual)).unwrap();
        assert_eq!(residuals, expected);
        assert!(!residuals.passes());
    }
}

#[test]
fn unused_rows_are_validated_and_excluded_from_residuals() {
    let mut qp = QpProblem {
        h: scalar(2.0),
        c: scalar(-4.0),
        a: Mat {
            data: [[1.0], [f64::MAX]],
        },
        b: Mat {
            data: [[1.0], [-f64::MAX]],
        },
        active_rows: 1,
    };
    let z = scalar(1.0);
    let mut dual = Mat {
        data: [[2.0], [-f64::MAX]],
    };
    assert_eq!(qp.kkt_residuals(&z, &dual), Ok(OPTIMUM));

    let invalid = Err(AegisError::NonFiniteInput);
    qp.a.data[1][0] = f64::NAN;
    assert_eq!(qp.kkt_residuals(&z, &dual), invalid);
    qp.a.data[1][0] = 0.0;
    qp.b.data[1][0] = f64::NAN;
    assert_eq!(qp.kkt_residuals(&z, &dual), invalid);
    qp.b.data[1][0] = 0.0;
    dual.data[1][0] = f64::NAN;
    assert_eq!(qp.kkt_residuals(&z, &dual), invalid);
}

#[test]
fn rejects_excess_row_capacity_before_non_finite_inputs() {
    let mut qp = problem();
    qp.active_rows = 2;
    qp.h = scalar(f64::NAN);
    assert_eq!(
        qp.kkt_residuals(&scalar(1.0), &scalar(2.0)),
        Err(AegisError::ActiveRowCapacityExceeded)
    );
}

#[test]
fn zero_capacity_still_evaluates_stationarity() {
    let qp = QpProblem {
        h: scalar(2.0),
        c: scalar(-4.0),
        a: Mat { data: [] },
        b: Mat { data: [] },
        active_rows: 0,
    };
    let residuals = qp.kkt_residuals(&scalar(1.0), &Mat { data: [] }).unwrap();
    assert_eq!(
        residuals,
        KktResiduals {
            stationarity: 2.0,
            min_multiplier: 0.0,
            ..OPTIMUM
        }
    );
}

#[test]
fn rejects_overflow_in_each_residual_computation() {
    let mut gradient = problem();
    gradient.h = scalar(f64::MAX);
    let mut violation = problem();
    violation.a = scalar(f64::MAX);
    let mut product = problem();
    product.b = scalar(f64::MAX);

    for (qp, z, dual) in [
        (gradient, 2.0, 0.0),
        (violation, 2.0, 0.0),
        (product, 1.0, 2.0),
    ] {
        assert_eq!(
            qp.kkt_residuals(&scalar(z), &scalar(dual)),
            Err(AegisError::NonFiniteInput)
        );
    }
}

#[test]
fn combines_multiple_rows_in_stationarity() {
    let qp = QpProblem {
        h: Mat {
            data: [[2.0, 0.0], [0.0, 4.0]],
        },
        c: Mat {
            data: [[-3.0], [-15.0]],
        },
        a: Mat {
            data: [[1.0, 2.0], [-2.0, 1.0]],
        },
        b: Mat {
            data: [[5.0], [0.0]],
        },
        active_rows: 2,
    };
    let z = Mat {
        data: [[1.0], [2.0]],
    };
    let lambda = Mat {
        data: [[3.0], [1.0]],
    };
    assert_eq!(
        qp.kkt_residuals(&z, &lambda),
        Ok(KktResiduals {
            min_multiplier: 1.0,
            ..OPTIMUM
        })
    );
}

#[test]
fn applies_strict_residual_limits_and_inclusive_dual_limit() {
    let mut residuals = KktResiduals {
        min_multiplier: -1e-9,
        ..OPTIMUM
    };
    assert!(residuals.passes());
    residuals.stationarity = 1e-7;
    assert!(!residuals.passes());
    residuals.stationarity = 0.0;
    residuals.primal_violation = 1e-7;
    assert!(!residuals.passes());
    residuals.primal_violation = 0.0;
    residuals.complementarity = 1e-7;
    assert!(!residuals.passes());
}

#[test]
fn rejects_invalid_reported_residuals() {
    for value in [-1.0, f64::NEG_INFINITY, f64::INFINITY, f64::NAN] {
        for residuals in [
            KktResiduals {
                stationarity: value,
                ..OPTIMUM
            },
            KktResiduals {
                primal_violation: value,
                ..OPTIMUM
            },
            KktResiduals {
                complementarity: value,
                ..OPTIMUM
            },
            KktResiduals {
                min_multiplier: value,
                ..OPTIMUM
            },
        ] {
            assert!(!residuals.passes(), "accepted {residuals:?}");
        }
    }
}
