use aegis_qp::{CycleReport, CycleTrace};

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
