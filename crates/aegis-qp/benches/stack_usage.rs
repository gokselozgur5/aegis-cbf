use aegis_linalg::Mat;
use aegis_qp::QpProblem;
use std::hint::black_box;
use std::time::Instant;

const SAMPLES: usize = 32;
const N: usize = 2;
const M: usize = 3;

fn problem() -> QpProblem<N, M> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[-0.25], [-0.5]],
        },
        a: Mat {
            data: [[1.0, 0.0], [2.0, 0.0], [0.0, 1.0]],
        },
        b: Mat {
            data: [[1.0], [2.0], [1.0]],
        },
        active_rows: M,
    }
}

fn main() {
    let setup = Instant::now();
    let qp = problem();
    let setup_ns = setup.elapsed().as_nanos();
    let mut samples = [0u128; SAMPLES];
    for sample in &mut samples {
        let start = Instant::now();
        black_box(qp.solve_active_set(16, 16).unwrap());
        *sample = start.elapsed().as_nanos();
    }
    samples.sort_unstable();
    println!(
        "target=thumbv7em-none-eabihf host={}",
        std::env::consts::ARCH
    );
    println!("flags=-C opt-level=3 bench profile");
    println!("workload=n{N} m{M} samples={SAMPLES}");
    println!("setup_ns={setup_ns}");
    println!(
        "solve_ns min={} median={} max={}",
        samples[0],
        samples[SAMPLES / 2],
        samples[SAMPLES - 1]
    );
}
