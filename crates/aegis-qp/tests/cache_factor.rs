use aegis_linalg::Mat;
use aegis_qp::{AdmmPrimal, QpProblem};

const SIGMA: f64 = 1e-6;

fn problem() -> QpProblem<2, 2> {
    QpProblem {
        h: Mat {
            data: [[4.0, 1.0], [1.0, 3.0]],
        },
        c: Mat { data: [[1.0]; 2] },
        a: Mat {
            data: [[1.0, 2.0], [0.0, 0.0]],
        },
        b: Mat { data: [[1.0]; 2] },
        active_rows: 1,
    }
}

fn check(cache: &mut AdmmPrimal<2, 2>, p: &QpProblem<2, 2>, rho: f64, sigma: f64, count: usize) {
    let rhs = Mat {
        data: [[1.0], [-2.0]],
    };
    let cold = p.factor_admm_primal(rho, sigma).unwrap().solve(&rhs);
    assert_eq!(cache.factor(p, rho, sigma).unwrap().solve(&rhs), cold);
    assert_eq!(cache.factorizations(), count);
}

#[test]
fn counts_only_factorizations() {
    let (mut p, mut cache) = (problem(), AdmmPrimal::default());
    assert_eq!(cache.factorizations(), 0);
    for c in [1.0, 2.0, 3.0] {
        p.c.data = [[c]; 2];
        check(&mut cache, &p, 1.0, SIGMA, 1);
    }
    check(&mut cache, &p, 2.0, SIGMA, 2);
    p.h.data[0][0] = 5.0;
    check(&mut cache, &p, 1.0, SIGMA, 3);
    p.a.data[0][1] = 3.0;
    check(&mut cache, &p, 1.0, SIGMA, 4);
    check(&mut cache, &p, 1.0, 2.0 * SIGMA, 5);
}
