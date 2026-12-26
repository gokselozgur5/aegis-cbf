use aegis_cli::grid::Grid;
use aegis_cli::viability::{
    checkpoint_viability, load_checkpoint, resume_viability, save_checkpoint,
};

const ACTIONS: [f64; 2] = [-1.0, 0.0];

fn drift(x: &[f64], u: &f64) -> Vec<f64> {
    vec![x[0] + 2.0 + u]
}

fn line() -> Grid {
    Grid::new(&[0.0], &[7.0], &[1.0]).unwrap()
}

#[test]
fn every_stop_point_survives_a_round_trip() {
    let grid = line();
    let fresh = checkpoint_viability(&grid, &[true; 8], &ACTIONS, drift, 20).unwrap();
    for stop in 0..=fresh.run().updates {
        let saved = checkpoint_viability(&grid, &[true; 8], &ACTIONS, drift, stop).unwrap();
        let text = save_checkpoint(&saved).unwrap();
        drop(saved);
        let loaded = load_checkpoint(&text).unwrap();
        let resumed = resume_viability(&loaded, &grid, &ACTIONS, drift, 20).unwrap();
        assert_eq!(resumed.run(), fresh.run(), "stopped after {stop}");
    }
}
