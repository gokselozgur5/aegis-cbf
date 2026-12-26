use aegis_linalg::Mat;
use aegis_qp::{AdmmError, AdmmPrimal, QpProblem};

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

#[test]
fn failed_calls_keep_the_count_and_the_cached_factor() {
    let (p, mut cache) = (problem(), AdmmPrimal::default());
    check(&mut cache, &p, 1.0, SIGMA, 1);
    for rho in [0.0, f64::NAN] {
        let error = cache.factor(&p, rho, SIGMA).err();
        assert_eq!(error, Some(AdmmError::InvalidPenalty));
        assert_eq!(cache.factorizations(), 1);
        check(&mut cache, &p, 1.0, SIGMA, 1);
    }
}

// Only the active rows of `A` take part in the key.
#[test]
fn padded_row_change_keeps_the_cached_factor() {
    let (mut p, mut cache) = (problem(), AdmmPrimal::default());
    let rhs = Mat {
        data: [[1.0], [-2.0]],
    };
    let first = cache.factor(&p, 1.0, SIGMA).unwrap().solve(&rhs);
    p.a.data[1][0] = 7.0;
    let second = cache.factor(&p, 1.0, SIGMA).unwrap().solve(&rhs);
    assert_eq!(second, first);
    assert_eq!(cache.factorizations(), 1);
}

#[test]
fn active_entry_change_refactors() {
    let (mut p, mut cache) = (problem(), AdmmPrimal::default());
    check(&mut cache, &p, 1.0, SIGMA, 1);
    p.a.data[0][0] = 7.0;
    check(&mut cache, &p, 1.0, SIGMA, 2);
}

#[test]
fn active_row_count_change_refactors() {
    let (mut p, mut cache) = (problem(), AdmmPrimal::default());
    check(&mut cache, &p, 1.0, SIGMA, 1);
    p.active_rows = 2;
    check(&mut cache, &p, 1.0, SIGMA, 2);
}
