use aegis_linalg::Mat;
use aegis_mpc::{LinearModel, SparseHorizon};

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn model(offset: f64) -> LinearModel<1, 1> {
    LinearModel {
        a: scalar(2.0),
        b: scalar(1.0),
        offset: scalar(offset),
    }
}

#[test]
fn initial_state_and_offset_restrict_the_first_stage() {
    let sparse = SparseHorizon::<1, 1, 3>::new(&scalar(1.0), &[model(0.5); 2]).unwrap();
    let [first, second] = sparse.stages() else {
        panic!("expected two stages");
    };
    assert_eq!((first.a, first.offset), (scalar(0.0), scalar(2.5)));
    assert_eq!((second.a, second.offset), (scalar(2.0), scalar(0.5)));
}
