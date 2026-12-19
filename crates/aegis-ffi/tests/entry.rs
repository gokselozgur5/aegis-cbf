use aegis_ffi::{aegis_shield_step, ShieldInput, ShieldStatus, ShieldWorkspace};
use std::mem::{size_of, size_of_val};

fn fixture() -> (ShieldWorkspace, ShieldInput) {
    let workspace = ShieldWorkspace {
        h: [
            [2., 0., 0., 0.],
            [0., 2., 0., 0.],
            [0., 0., 2., 0.],
            [0., 0., 0., 2.],
        ],
        c: [0.5, 0., 0., 0.],
        a: core::array::from_fn(|i| [if i == 0 { 1. } else { 0. }, 0., 0., 0.]),
        b: [0.25; 16],
        active_rows: 1,
    };
    let input = ShieldInput {
        state: [1.0, 2.0, 3.0, 4.0],
        nominal: [1.0, 0.5, 0.0, -0.5],
        lower: [-2.0; 4],
        upper: [2.0; 4],
        braking: [0.0; 4],
        phase_one_budget: 32,
        iteration_budget: 32,
    };
    (workspace, input)
}

fn invoke(workspace: &ShieldWorkspace, input: &ShieldInput, output: &mut [f64; 4]) -> i32 {
    // SAFETY: The references supply disjoint, aligned regions of the exact sizes.
    unsafe {
        aegis_shield_step(
            workspace,
            size_of_val(workspace),
            input,
            size_of_val(input),
            output.as_mut_ptr(),
            size_of::<[f64; 4]>(),
        )
    }
}

#[test]
fn invalid_nominal_preserves_output() {
    let (workspace, mut input) = fixture();
    input.nominal[0] = f64::NAN;
    let mut output = [99.; 4];
    assert_eq!(invoke(&workspace, &input, &mut output), 2);
    assert_eq!(output, [99.; 4]);
}
