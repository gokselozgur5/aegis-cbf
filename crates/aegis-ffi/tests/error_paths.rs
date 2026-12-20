use aegis_ffi::{aegis_shield_step, ShieldInput, ShieldWorkspace};
use std::mem::size_of_val;

const FIRST_ERROR: i32 = 2;
const UNCHANGED: [f64; 4] = [99.; 4];

fn host_fixture() -> (ShieldWorkspace, ShieldInput) {
    let mut workspace = ShieldWorkspace::default();
    for i in 0..4 {
        workspace.h[i][i] = 2.;
    }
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

#[test]
fn combined_faults_use_isolated_host_fixtures() {
    assert!(include_str!("../src/aegis.h").contains("AEGIS_STATUS_INVALID_INPUT INT32_C(2)"));
    let (workspace, mut input) = host_fixture();
    input.state[0] = f64::NAN;
    let mut output = UNCHANGED;
    let wb = size_of_val(&workspace);
    let ib = size_of_val(&input);
    let ob = size_of_val(&output);
    // SAFETY: Short workspace length is rejected before any buffer access.
    let status =
        unsafe { aegis_shield_step(&workspace, wb - 1, &input, ib, output.as_mut_ptr(), ob) };
    assert_eq!(status, FIRST_ERROR);
    assert_eq!(output, UNCHANGED);
}
