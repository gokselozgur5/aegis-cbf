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

#[test]
fn invalid_buffers_preserve_output() {
    let (workspace, input) = fixture();
    let w = &raw const workspace;
    let i = &raw const input;
    let wb = size_of_val(&workspace);
    let ib = size_of_val(&input);
    let ob = size_of::<[f64; 4]>();
    let mut output = [99.; 4];
    let o = output.as_mut_ptr();
    let cases = [
        (core::ptr::null(), wb, i, ib, o, ob),
        (w, wb, core::ptr::null(), ib, o, ob),
        (w, wb, i, ib, core::ptr::null_mut(), ob),
        (w, wb - 1, i, ib, o, ob),
        (w, wb, i, ib + 1, o, ob),
        (w, wb, i, ib, o, ob - 1),
        (w.wrapping_byte_add(1), wb, i, ib, o, ob),
        (w, wb, i.wrapping_byte_add(1), ib, o, ob),
        (w, wb, i, ib, o.wrapping_byte_add(1), ob),
        (w, wb, i, ib, i.cast::<f64>().cast_mut(), ob),
        (w, wb, w.cast(), ib, o, ob),
        (
            w.with_addr(usize::MAX & !(ShieldWorkspace::ALIGN - 1)),
            wb,
            i,
            ib,
            o,
            ob,
        ),
    ];
    for (w, wb, i, ib, o, ob) in cases {
        // SAFETY: Each case fails a structural check before any access.
        let status = unsafe { aegis_shield_step(w, wb, i, ib, o, ob) };
        assert_eq!(status, ShieldStatus::InvalidInput as i32);
        assert_eq!(output, [99.; 4]);
        assert_eq!(input.state, [1., 2., 3., 4.]);
    }
}

#[test]
fn numeric_validation_precedes_solver_failure() {
    let invalid_cases: [fn(&mut ShieldWorkspace, &mut ShieldInput); 10] = [
        |_, input| input.state[3] = f64::INFINITY,
        |_, input| input.lower[0] = f64::NAN,
        |_, input| input.upper[0] = -3.0,
        |_, input| input.braking[0] = 3.0,
        |_, input| input.phase_one_budget = ShieldInput::MAX_BUDGET + 1,
        |workspace, _| workspace.active_rows = 9,
        |workspace, _| workspace.h[3][3] = f64::NAN,
        |workspace, _| workspace.c[3] = f64::NAN,
        |workspace, _| workspace.a[15][3] = f64::INFINITY,
        |workspace, _| workspace.b[15] = f64::NAN,
    ];
    let (mut workspace, input) = fixture();
    workspace.h = [[0.; 4]; 4];
    let mut output = [99.; 4];
    assert_eq!(
        invoke(&workspace, &input, &mut output),
        ShieldStatus::Fallback as i32
    );
    assert_eq!(output, input.braking);

    for invalidate in invalid_cases {
        let (mut workspace, mut input) = fixture();
        workspace.h = [[0.; 4]; 4];
        invalidate(&mut workspace, &mut input);
        let mut output = [99.; 4];
        assert_eq!(
            invoke(&workspace, &input, &mut output),
            ShieldStatus::InvalidInput as i32
        );
        assert_eq!(output, [99.; 4]);
    }
}

#[test]
fn exhausted_step_writes_configured_braking() {
    let (workspace, mut input) = fixture();
    input.iteration_budget = 0;
    input.braking = [-0.5, 0.25, 0.0, 0.25];
    let mut output = [99.; 4];
    assert_eq!(
        invoke(&workspace, &input, &mut output),
        ShieldStatus::Exhausted as i32
    );
    assert_eq!(output, input.braking);
}
