use aegis_linalg::{ColVec, Mat};
use aegis_qp::{KktResiduals, QpProblem};

const SEED: u32 = 0x4b4b_5431;

fn sample(state: &mut u32) -> f64 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (f64::from(*state >> 28) - 8.0) / 4.0
}

fn certificate(state: &mut u32) -> (QpProblem<2, 3>, ColVec<2>, ColVec<3>) {
    let [x, y, h0, h1, u, v, a00, a01, a10, a11, a20, a21, slack] =
        core::array::from_fn(|_| sample(state));
    let (h0, h1, u, v, slack) = (h0 + 3.0, h1 + 3.0, u + 3.0, v + 3.0, slack + 3.0);
    let c0 = -(h0 * x + a00 * u + a10 * v);
    let c1 = -(h1 * y + a01 * u + a11 * v);
    let b0 = a00 * x + a01 * y;
    let b1 = a10 * x + a11 * y;
    let b2 = a20 * x + a21 * y + slack;
    let z = Mat { data: [[x], [y]] };
    let lambda = Mat {
        data: [[u], [v], [0.0]],
    };
    let qp = QpProblem {
        h: Mat {
            data: [[h0, 0.0], [0.0, h1]],
        },
        c: Mat { data: [[c0], [c1]] },
        a: Mat {
            data: [[a00, a01], [a10, a11], [a20, a21]],
        },
        b: Mat {
            data: [[b0], [b1], [b2]],
        },
        active_rows: 3,
    };
    (qp, z, lambda)
}

const CASES: usize = 1_024;

#[test]
fn seeded_optimality_certificates_pass() {
    let mut state = SEED;
    let mut maxima = [0.0_f64; 4];
    for case in 0..CASES {
        let (qp, z, lambda) = certificate(&mut state);
        let residuals = qp.kkt_residuals(&z, &lambda).unwrap_or_else(|error| {
            panic!(
                "seed {SEED:#010x}, first failing case {case}: {error:?}; prior maxima {maxima:?}"
            )
        });
        let magnitudes = [
            residuals.stationarity,
            residuals.primal_violation,
            (-residuals.min_multiplier).max(0.0),
            residuals.complementarity,
        ];
        for (maximum, magnitude) in maxima.iter_mut().zip(magnitudes) {
            *maximum = maximum.max(magnitude);
        }
        assert!(
            residuals.passes() && magnitudes == [0.0; 4],
            "seed {SEED:#010x}, first failing case {case}: {residuals:?}; maxima {maxima:?}"
        );
    }
    println!(
        "seed {SEED:#010x}, {CASES} cases; maxima (stationarity, primal violation, dual violation, complementarity): {maxima:?}"
    );
}

#[test]
fn seeded_mutations_isolate_kkt_failures() {
    let mut state = SEED;
    for case in 0..CASES {
        let (qp, z, lambda) = certificate(&mut state);
        let check = |kind, qp: QpProblem<2, 3>, lambda, primal, dual, product| {
            let context = || format!("seed {SEED:#010x}, first failing case {case}, {kind}");
            let actual = qp
                .kkt_residuals(&z, &lambda)
                .unwrap_or_else(|error| panic!("{}: {error:?}", context()));
            let expected = KktResiduals {
                stationarity: 0.0,
                primal_violation: primal,
                min_multiplier: dual,
                complementarity: product,
            };
            assert_eq!(actual, expected, "{}", context());
            assert!(!actual.passes(), "accepted {}", context());
        };

        let mut infeasible = qp;
        let [a20, a21] = qp.a.data[2];
        let [[x], [y]] = z.data;
        infeasible.b.data[2][0] = a20 * x + a21 * y - 1.0;
        check("primal feasibility", infeasible, lambda, 1.0, 0.0, 0.0);

        let mut negative_dual = qp;
        let mut flipped = lambda;
        let u = lambda.data[0][0];
        flipped.data[0][0] = -u;
        for (linear, coefficient) in negative_dual.c.data.iter_mut().zip(qp.a.data[0]) {
            linear[0] += 2.0 * coefficient * u;
        }
        check("dual feasibility", negative_dual, flipped, 0.0, -u, 0.0);

        let mut noncomplementary = qp;
        noncomplementary.b.data[0][0] += 1.0;
        check("complementarity", noncomplementary, lambda, 0.0, 0.0, u);
    }
}

#[test]
fn accepts_a_tight_row_with_zero_multiplier() {
    let mut state = SEED;
    let (mut qp, z, lambda) = certificate(&mut state);
    let [[x], [y]] = z.data;
    let [a20, a21] = qp.a.data[2];
    qp.b.data[2][0] = a20 * x + a21 * y;

    assert_eq!(
        qp.kkt_residuals(&z, &lambda),
        Ok(KktResiduals {
            stationarity: 0.0,
            primal_violation: 0.0,
            min_multiplier: 0.0,
            complementarity: 0.0,
        })
    );
}

#[test]
fn solves_seeded_manufactured_problems() {
    let mut state = SEED;
    for case in 0..CASES {
        let seed = state;
        let [x, y, d0, d1, coupling] = core::array::from_fn(|_| sample(&mut state));
        let optimum = [x + 6.0, y];
        // Strict diagonal dominance makes the symmetric Hessian positive definite.
        let off_diagonal = coupling / 4.0 + 1.0;
        let h = [[d0 + 5.0, off_diagonal], [off_diagonal, d1 + 5.0]];
        let a = [[1.0, -1.0], [1.0, 0.5], [1.0, 1.5]];
        let active_sets: [&[usize]; 8] = [&[], &[0], &[1], &[0, 1], &[2], &[0, 2], &[1, 2], &[1]];
        let pattern = case % active_sets.len();
        let active = active_sets[pattern];
        let weakly_active = pattern == 7;
        let lambda = [0, 1, 2].map(|i| {
            let weight = sample(&mut state) + 3.0;
            if active.contains(&i) && !weakly_active {
                weight
            } else {
                0.0
            }
        });
        let b = core::array::from_fn(|i| {
            let slack = if active.contains(&i) { 0.0 } else { 2.0 };
            [a[i][0] * optimum[0] + a[i][1] * optimum[1] + slack]
        });
        let c = core::array::from_fn(|j| {
            let force = a[0][j] * lambda[0] + a[1][j] * lambda[1] + a[2][j] * lambda[2];
            [-h[j][0] * optimum[0] - h[j][1] * optimum[1] - force]
        });
        let qp = QpProblem {
            h: Mat { data: h },
            c: Mat { data: c },
            a: Mat { data: a },
            b: Mat { data: b },
            active_rows: 3,
        };
        let context = || format!("case {case}, seed {seed:#010x}, expected active set {active:?}");
        let solution = qp.solve_active_set(0, 64).unwrap_or_else(|error| {
            panic!("{}: {error:?}", context());
        });
        let [[x], [y]] = solution.primal.data;
        let multipliers = solution.multipliers.data;
        for (i, ((row, [bound]), [weight])) in a.into_iter().zip(b).zip(multipliers).enumerate() {
            let violation = row[0] * x + row[1] * y - bound;
            let complementarity = weight * violation;
            assert!(
                violation.is_finite() && violation < 1e-7,
                "{}: row {i}, primal violation {violation}",
                context()
            );
            assert!(
                weight.is_finite() && weight >= -1e-9,
                "{}: row {i}, multiplier {weight}",
                context()
            );
            assert!(
                complementarity.abs() < 1e-7,
                "{}: row {i}, complementarity {complementarity}",
                context()
            );
        }
        for (j, (row, [linear])) in h.into_iter().zip(c).enumerate() {
            let dual: f64 = a
                .iter()
                .zip(multipliers)
                .map(|(row, [weight])| row[j] * weight)
                .sum();
            let stationarity = row[0] * x + row[1] * y + linear + dual;
            assert!(
                stationarity.abs() < 1e-7,
                "{}: coordinate {j}, stationarity {stationarity}",
                context()
            );
        }
        for ([actual], expected) in solution.primal.data.into_iter().zip(optimum) {
            let error = (actual - expected).abs();
            assert!(error < 1e-7, "{}: primal error {error}", context());
        }
    }
}
