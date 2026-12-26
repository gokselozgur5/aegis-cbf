use aegis_linalg::{ColVec, Mat};
use aegis_mpc::{reference_errors, LinearModel};

fn scalar(value: f64) -> ColVec<1> {
    Mat { data: [[value]] }
}

fn model(offset: f64) -> LinearModel<1, 1> {
    LinearModel {
        a: scalar(1.0),
        b: scalar(1.0),
        offset: scalar(offset),
    }
}

#[test]
fn errors_match_direct_simulation_with_a_separate_terminal_reference() {
    let models = [model(0.5); 2];
    let controls = [scalar(1.0); 2];
    let references = [scalar(1.0), scalar(2.0)];
    let predicted =
        reference_errors::<1, 1, 3>(&scalar(0.0), &models, &controls, &references, &scalar(10.0))
            .unwrap();

    let mut state = 0.0;
    let mut expected = [scalar(0.0); 3];
    for step in 0..2 {
        state = state + 1.0 + 0.5;
        expected[step] = scalar(state - references[step].data[0][0]);
    }
    assert_eq!(expected, [scalar(0.5), scalar(1.0), scalar(0.0)]);
    assert_eq!(predicted.stages, expected);
    assert_eq!(predicted.terminal, scalar(state - 10.0));
    assert_eq!(predicted.terminal, scalar(-7.0));
}
