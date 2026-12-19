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

#[test]
fn rejects_nonfinite_in_every_float_slot() {
    let expected = GUARDED_OUTPUT.map(|row| row.map(f64::to_bits));
    for slot in 0..120 {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let (mut workspace, mut input) = fixture();
            let fields: [(&str, &mut [f64]); 9] = [
                ("state", &mut input.state),
                ("nominal", &mut input.nominal),
                ("lower", &mut input.lower),
                ("upper", &mut input.upper),
                ("braking", &mut input.braking),
                ("h", workspace.h.as_flattened_mut()),
                ("c", &mut workspace.c),
                ("a", workspace.a.as_flattened_mut()),
                ("b", &mut workspace.b),
            ];
            let (field, index, coefficient) = fields
                .into_iter()
                .flat_map(|(name, values)| {
                    values
                        .iter_mut()
                        .enumerate()
                        .map(move |(index, coefficient)| (name, index, coefficient))
                })
                .nth(slot)
                .expect("the C inputs contain 120 floating-point slots");
            *coefficient = value;

            let mut guarded = GUARDED_OUTPUT;
            let status = invoke(&workspace, &input, &mut guarded[1]);
            assert_eq!(status, 2, "{field}[{index}] = {value:?}");
            assert_eq!(
                guarded.map(|row| row.map(f64::to_bits)),
                expected,
                "{field}[{index}] = {value:?} changed output or guard bytes"
            );
        }
    }
}
