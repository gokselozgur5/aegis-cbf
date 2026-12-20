use aegis_ffi::{aegis_shield_step, ShieldInput, ShieldWorkspace};
use std::mem::size_of_val;

const FIRST_ERROR: i32 = 2;
const UNCHANGED: [f64; 4] = [99.; 4];

fn host_fixture() -> (ShieldWorkspace, ShieldInput) {
    let mut workspace = ShieldWorkspace {
        h: core::array::from_fn(|i| core::array::from_fn(|j| if i == j { 2. } else { 0. })),
        ..ShieldWorkspace::default()
    };
    workspace.a[0][0] = 1.;
    workspace.b[0] = 1.;
    workspace.active_rows = 1;
    (
        workspace,
        ShieldInput {
            state: [1., 2., 3., 4.],
            nominal: [0.25; 4],
            lower: [-2.; 4],
            upper: [2.; 4],
            braking: [0.; 4],
            phase_one_budget: 32,
            iteration_budget: 32,
        },
    )
}

fn rejected(
    workspace: *const ShieldWorkspace,
    workspace_bytes: usize,
    input: *const ShieldInput,
    input_bytes: usize,
    output_bytes: usize,
) {
    let mut output = UNCHANGED;
    // SAFETY: Combined faults must fail before dereference or output writes.
    let status = unsafe {
        aegis_shield_step(
            workspace,
            workspace_bytes,
            input,
            input_bytes,
            output.as_mut_ptr(),
            output_bytes,
        )
    };
    assert_eq!(status, FIRST_ERROR);
    assert_eq!(output, UNCHANGED);
}

#[test]
fn combined_faults_use_isolated_host_fixtures() {
    assert!(include_str!("../src/aegis.h").contains("AEGIS_STATUS_INVALID_INPUT INT32_C(2)"));
    let (workspace, mut input) = host_fixture();
    input.state[0] = f64::NAN;
    let wb = size_of_val(&workspace);
    let ib = size_of_val(&input);
    let ob = size_of_val(&UNCHANGED);
    rejected(&workspace, wb - 1, &input, ib, ob);

    let (workspace, mut input) = host_fixture();
    input.iteration_budget = ShieldInput::MAX_BUDGET + 1;
    rejected(
        &workspace,
        size_of_val(&workspace),
        core::ptr::null(),
        size_of_val(&input),
        size_of_val(&UNCHANGED),
    );

    let (workspace, mut input) = host_fixture();
    input.lower[0] = 3.;
    rejected(
        core::ptr::null(),
        size_of_val(&workspace) - 1,
        &input,
        size_of_val(&input),
        size_of_val(&UNCHANGED) - 1,
    );
}

#[test]
fn rejected_calls_keep_the_documented_first_error() {
    assert!(include_str!("../src/aegis.h").contains("AEGIS_STATUS_INVALID_INPUT INT32_C(2)"));

    let (mut workspace, mut input) = host_fixture();
    workspace.h = [[0.; 4]; 4];
    input.nominal[1] = f64::NAN;
    rejected(
        &workspace,
        size_of_val(&workspace),
        &input,
        size_of_val(&input),
        size_of_val(&UNCHANGED),
    );

    let (workspace, mut input) = host_fixture();
    input.braking[2] = f64::INFINITY;
    rejected(
        &workspace,
        size_of_val(&workspace),
        &input,
        size_of_val(&input) - 1,
        size_of_val(&UNCHANGED),
    );

    let (workspace, mut input) = host_fixture();
    input.upper[3] = -3.;
    rejected(
        &workspace,
        size_of_val(&workspace),
        &input,
        size_of_val(&input),
        size_of_val(&UNCHANGED) - 1,
    );
}
