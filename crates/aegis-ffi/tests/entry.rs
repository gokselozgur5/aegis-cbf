use aegis_cbf::fallback::{BrakingFilter, FilterOutcome};
use aegis_ffi::{aegis_shield_step, ShieldInput, ShieldStatus, ShieldWorkspace};
use aegis_linalg::Mat;
use aegis_qp::QpProblem;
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

#[test]
fn c_step_matches_native_constrained_solution() {
    let (workspace, input) = fixture();
    let col = |values: [f64; 4]| Mat {
        data: values.map(|x| [x]),
    };
    let mut problem = QpProblem::try_from(&workspace).unwrap();
    problem.c = col([-1.5, -1.0, 0.0, 1.0]);
    let filter =
        BrakingFilter::new(col(input.lower), col(input.upper), col(input.braking)).unwrap();
    let FilterOutcome::Optimal(native) = filter.filter(&col(input.state), problem, 32, 32) else {
        panic!("expected a constrained optimum");
    };
    let mut output = [99.0; 4];
    assert_eq!(
        invoke(&workspace, &input, &mut output),
        ShieldStatus::Optimal as i32
    );
    assert_eq!(output, native.data.map(|[value]| value));
    assert!((output[0] - 0.25).abs() < 1e-9);
}
