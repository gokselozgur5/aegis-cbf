use aegis_cbf::fallback::{BrakingFilter, FallbackReason, FilterOutcome};
use aegis_cli::record::{write_csv, RecordError, SimulationRecord};
use aegis_cli::scenario::{load_scenario, Scenario};
use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;

const CORNER: &str = r#"{
    "state_dim": 2, "input_dim": 2, "initial_state": [0, 0],
    "actuator_lower": [-2, -2], "actuator_upper": [3, 4],
    "braking": [-1.5, -2], "dt": 0.125, "steps": 6,
    "constraints": [[1, 1], [0, 1]], "constraint_limits": [2, 1]
}"#;

fn column(values: &[f64]) -> ColVec<2> {
    let [x, y] = values else {
        panic!("expected two components, got {values:?}");
    };
    Mat { data: [[*x], [*y]] }
}

fn filter(scenario: &Scenario) -> BrakingFilter<2> {
    let (lower, upper) = scenario.actuator_bounds();
    BrakingFilter::new(column(lower), column(upper), column(scenario.braking()))
        .expect("valid braking configuration")
}

fn problem(scenario: &Scenario, vertical_drift: f64) -> QpProblem<2, 6> {
    let (rows, limits) = scenario.constraints();
    let mut a = [[0.0; 2]; 6];
    let mut b = [[0.0]; 6];
    // At the origin, h' + h >= 0 requires row * (u + drift) <= limit.
    for (i, (row, &limit)) in rows.iter().zip(limits).enumerate() {
        a[i].copy_from_slice(row);
        b[i] = [limit - row[1] * vertical_drift];
    }
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: column(&[-2.0, -3.0]),
        a: Mat { data: a },
        b: Mat { data: b },
        active_rows: rows.len(),
    }
}

#[test]
fn converges_at_intersecting_barriers() {
    let scenario = load_scenario(CORNER).expect("valid corner scenario");
    let state = column(scenario.initial_state());
    let outcome = filter(&scenario).filter(&state, problem(&scenario, 0.0), 64, 64);
    let FilterOutcome::Optimal(control) = outcome else {
        panic!("zero drift: expected convergence, got {outcome:?}");
    };
    let [[x], [y]] = control.data;
    assert!((x + y - 2.0).abs() <= 1e-7, "{control:?}");
    assert!((y - 1.0).abs() <= 1e-7, "{control:?}");
}

#[test]
fn contradictory_actuator_and_barrier_bounds_select_braking() {
    let scenario = load_scenario(CORNER).expect("valid corner scenario");
    let state = column(scenario.initial_state());
    // The vertical barrier requires u_y + 4 <= 1, but the actuator requires u_y >= -2.
    let outcome = filter(&scenario).filter(&state, problem(&scenario, 4.0), 64, 64);
    assert_eq!(
        outcome,
        FilterOutcome::FallbackBraking {
            control: column(scenario.braking()),
            reason: FallbackReason::PrimalInfeasible,
        },
        "vertical drift 4"
    );
}

fn record(
    scenario: &Scenario,
    step: usize,
    outcome: FilterOutcome<2>,
) -> Result<Vec<u8>, RecordError> {
    let (control, active_rows, status) = match outcome {
        FilterOutcome::Optimal(control) => (control, 2, String::from("Optimal")),
        FilterOutcome::FallbackBraking { control, reason } => {
            (control, 0, format!("FallbackBraking({reason:?})"))
        }
    };
    let [[x], [y]] = control.data;
    let mut csv = Vec::new();
    write_csv(
        &mut csv,
        scenario,
        &[SimulationRecord {
            time: step as f64 * scenario.time_settings().0,
            margins: scenario.constraints().1,
            chosen_action: &[x, y],
            active_rows,
            solver_status: &status,
        }],
    )?;
    Ok(csv)
}

#[test]
fn replays_corner_and_conflict_byte_for_byte() {
    let scenario = load_scenario(CORNER).expect("valid corner scenario");
    let state = column(scenario.initial_state());
    let (first, second) = (filter(&scenario), filter(&scenario));
    let cases = [
        (0.0, 64, None),
        (4.0, 64, Some(FallbackReason::PrimalInfeasible)),
        (0.0, 64, None),
        (0.0, 0, Some(FallbackReason::IterationLimit)),
        (f64::NAN, 64, Some(FallbackReason::NonFiniteInput)),
        (0.0, 64, None),
    ];
    for (step, (drift, budget, expected)) in cases.into_iter().enumerate() {
        let context = format!("step {step}, vertical drift {drift}, search budget {budget}");
        let qp = problem(&scenario, drift);
        let a = first.filter(&state, qp, 64, budget);
        let b = second.filter(&state, qp, 64, budget);
        let status = match expected {
            Some(reason) => {
                assert_eq!(
                    a,
                    FilterOutcome::FallbackBraking {
                        control: column(scenario.braking()),
                        reason,
                    },
                    "{context}"
                );
                format!("FallbackBraking({reason:?})")
            }
            None => {
                let FilterOutcome::Optimal(control) = a else {
                    panic!("{context}: expected convergence, got {a:?}");
                };
                let [[x], [y]] = control.data;
                assert!((x + y - 2.0).abs() <= 1e-7, "{context}: {control:?}");
                assert!((y - 1.0).abs() <= 1e-7, "{context}: {control:?}");
                String::from("Optimal")
            }
        };
        assert_eq!(a, b, "{context}");
        let output = |outcome| record(&scenario, step, outcome).expect(&context);
        let csv = output(a);
        assert_eq!(csv, output(b), "{context}");
        let suffix = format!(",\"{status}\"\r\n");
        assert!(csv.ends_with(suffix.as_bytes()), "{context}");
    }
}
