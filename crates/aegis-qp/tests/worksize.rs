use aegis_linalg::{ColVec, Mat};
use aegis_qp::{ActiveSetError, ActiveSetWorkspace, QpProblem};
use core::alloc::Layout;

fn check_layout<const N: usize, const M: usize>() -> usize {
    let workspace = ActiveSetWorkspace::<N, M>::new();
    let layout = Layout::for_value(&workspace);
    assert_eq!(ActiveSetWorkspace::<N, M>::SIZE, layout.size());
    assert_eq!(ActiveSetWorkspace::<N, M>::ALIGN, layout.align());

    let (owned_arrays, _) = Layout::new::<ColVec<N>>()
        .extend(Layout::new::<[usize; M]>())
        .unwrap();
    assert_eq!(layout, owned_arrays.pad_to_align());
    layout.size()
}

#[test]
fn layout_matches_solver_storage_for_both_capacities() {
    let baseline = check_layout::<2, 3>();
    assert!(check_layout::<5, 3>() > baseline);
    assert!(check_layout::<2, 7>() > baseline);
    check_layout::<0, 0>();
}

#[test]
fn workspace_can_be_reused_after_a_partial_solve() {
    let mut problem = QpProblem {
        h: Mat { data: [[1.0]] },
        c: Mat { data: [[-2.0]] },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[1.0]] },
        active_rows: 1,
    };
    let mut workspace = ActiveSetWorkspace::new();
    assert_eq!(
        problem.solve_active_set_with_trace_in(0, 1, &mut workspace, |_| {}),
        Err(ActiveSetError::IterationLimitReached)
    );
    problem.c.data = [[-0.25]];
    let solution = problem
        .solve_active_set_with_trace_in(0, 2, &mut workspace, |_| {})
        .unwrap();
    assert_eq!(solution.primal.data, [[0.25]]);
    assert_eq!(solution.multipliers.data, [[0.0]]);
    assert!(solution.residuals.passes());
}
