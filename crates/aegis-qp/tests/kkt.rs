use aegis_linalg::{ColVec, Mat};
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
