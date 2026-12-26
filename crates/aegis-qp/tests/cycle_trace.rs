use aegis_qp::{CycleReport, CycleTrace, CycleTraceError};

fn reports(steps: [(&[usize], f64); 3]) -> [Option<CycleReport>; 3] {
    let mut trace = CycleTrace::<2, 4>::new();
    steps.map(|(rows, objective)| trace.record(rows, objective).unwrap())
}

fn second_step_cycle() -> [Option<CycleReport>; 3] {
    let report = CycleReport {
        step: 2,
        first_visit: 0,
    };
    [None, None, Some(report)]
}

#[test]
fn stalled_revisit_names_the_first_visit() {
    let found = reports([(&[0], 5.0), (&[1], 5.0), (&[0], 5.0)]);
    assert_eq!(found, second_step_cycle());
}

#[test]
fn productive_revisit_is_not_cycling() {
    let found = reports([(&[0], 5.0), (&[1], 4.0), (&[0], 3.0)]);
    assert_eq!(found, [None; 3]);
}

#[test]
fn stall_without_a_repeated_set_is_not_cycling() {
    let found = reports([(&[0], 5.0), (&[1], 5.0), (&[0, 1], 5.0)]);
    assert_eq!(found, [None; 3]);
}

#[test]
fn row_order_does_not_change_the_set() {
    let found = reports([(&[0, 1], 5.0), (&[1], 5.0), (&[1, 0], 6.0)]);
    assert_eq!(found, second_step_cycle());
}

#[test]
fn a_visit_outside_the_window_is_forgotten() {
    let mut trace = CycleTrace::<3, 2>::new();
    for rows in [&[0], &[1], &[2], &[0]] {
        assert_eq!(trace.record(rows, 5.0), Ok(None));
        assert!(trace.len() <= 2);
    }
    let kept = CycleReport {
        step: 4,
        first_visit: 2,
    };
    assert_eq!(trace.record(&[2], 5.0), Ok(Some(kept)));
    assert_eq!(trace.len(), 2);
}

#[test]
fn zero_capacity_retains_nothing() {
    let mut trace = CycleTrace::<1, 0>::default();
    assert_eq!(trace.record(&[0], 5.0), Ok(None));
    assert_eq!(trace.record(&[0], 5.0), Ok(None));
    assert!(trace.is_empty());
}

#[test]
fn rejected_records_leave_the_trace_unchanged() {
    let mut trace = CycleTrace::<2, 4>::new();
    assert_eq!(trace.record(&[0], 5.0), Ok(None));
    let range = CycleTraceError::RowOutOfRange { row: 2 };
    assert_eq!(trace.record(&[2], 5.0), Err(range));
    let nan = CycleTraceError::NanObjective;
    assert_eq!(trace.record(&[0], f64::NAN), Err(nan));
    assert_eq!(trace.len(), 1);
    let report = CycleReport {
        step: 1,
        first_visit: 0,
    };
    assert_eq!(trace.record(&[0], 5.0), Ok(Some(report)));
}
