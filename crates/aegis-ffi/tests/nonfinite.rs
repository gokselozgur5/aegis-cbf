use aegis_ffi::{aegis_shield_step, ShieldInput, ShieldWorkspace};
use std::mem::size_of_val;

const GUARDED_OUTPUT: [[f64; 4]; 3] = [[-91.0; 4], [99.0; 4], [73.0; 4]];

fn fixture() -> (ShieldWorkspace, ShieldInput) {
    let workspace = ShieldWorkspace {
        h: std::array::from_fn(|row| std::array::from_fn(|col| if row == col { 2.0 } else { 0.0 })),
        c: [0.0; 4],
        a: [[1.0, 0.0, 0.0, 0.0]; 16],
        b: [1.0; 16],
        active_rows: 1,
    };
    let input = ShieldInput {
        state: [1.0, 2.0, 3.0, 4.0],
        nominal: [0.25; 4],
        lower: [-2.0; 4],
        upper: [2.0; 4],
        braking: [-0.5, 0.25, 0.0, 0.5],
        phase_one_budget: 32,
        iteration_budget: 32,
    };
    (workspace, input)
}

fn invoke(workspace: &ShieldWorkspace, input: &ShieldInput, output: &mut [f64; 4]) -> i32 {
    // SAFETY: Typed references provide initialized, aligned and disjoint buffers.
    // The output is exclusively borrowed and all lengths match the referenced types.
    unsafe {
        aegis_shield_step(
            workspace,
            size_of_val(workspace),
            input,
            size_of_val(input),
            output.as_mut_ptr(),
            size_of_val(output),
        )
    }
}

#[test]
fn finite_exhausted_budget_writes_braking() {
    let (workspace, mut input) = fixture();
    input.iteration_budget = 0;
    let mut guarded = GUARDED_OUTPUT;
    assert_eq!(invoke(&workspace, &input, &mut guarded[1]), 4);
    let expected = [GUARDED_OUTPUT[0], input.braking, GUARDED_OUTPUT[2]];
    assert_eq!(guarded, expected);
}
