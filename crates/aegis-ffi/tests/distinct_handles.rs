use aegis_ffi::{aegis_shield_step, ShieldInput, ShieldWorkspace};

fn workspace(limit: f64) -> ShieldWorkspace {
    let mut workspace = ShieldWorkspace::default();
    for (index, row) in workspace.h.iter_mut().enumerate() {
        row[index] = 2.;
    }
    workspace.a[0][0] = 1.;
    workspace.b[0] = limit;
    workspace.active_rows = 1;
    workspace
}

fn step(workspace: &ShieldWorkspace, nominal: f64) -> (i32, [f64; 4]) {
    let input = ShieldInput {
        state: [0.; 4],
        nominal: [nominal, 0., 0., 0.],
        lower: [-2.; 4],
        upper: [2.; 4],
        braking: [0.; 4],
        phase_one_budget: 32,
        iteration_budget: 32,
    };
    let mut output = [99.; 4];
    // SAFETY: The three live buffers are disjoint and have exact byte lengths.
    let status = unsafe {
        aegis_shield_step(
            workspace,
            size_of_val(workspace),
            &input,
            size_of_val(&input),
            output.as_mut_ptr(),
            size_of_val(&output),
        )
    };
    (status, output)
}

#[test]
fn distinct_workspaces_preserve_their_standalone_traces() {
    let (left, right) = (workspace(0.25), workspace(0.75));
    let (left_first, right_first) = (step(&left, 1.), step(&right, 1.));
    let left_trace = [left_first, step(&left, -0.25)];
    let right_trace = [right_first, step(&right, -0.75)];
    for (limit, second, trace) in [(0.25, -0.25, left_trace), (0.75, -0.75, right_trace)] {
        let standalone = workspace(limit);
        assert_eq!(trace, [step(&standalone, 1.), step(&standalone, second)]);
        assert_eq!(trace, [limit, second].map(|x| (0, [x, 0., 0., 0.])));
    }
}
