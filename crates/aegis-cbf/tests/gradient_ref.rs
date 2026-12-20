use aegis_cbf::affine::{evaluate_barrier, BarrierConstraint, ControlAffineSystem};
use aegis_cbf::lie::{first_order_row, BarrierRow, LieError};
use aegis_linalg::{ColVec, Mat};
use std::cell::Cell;

const SAMPLE_X: f64 = 0.5;
const SAMPLE_Y: f64 = 0.25;
const STEP: f64 = 1e-6;
const MATCH_TOL: f64 = 1e-8;
const AXES: [[f64; 2]; 2] = [[1.0, 0.0], [0.0, 1.0]];
const MIXED: [f64; 2] = [1.0, 1.0];

struct Disk;

impl BarrierConstraint<2> for Disk {
    fn value_and_gradient(&self, state: &ColVec<2>) -> (f64, ColVec<2>) {
        let [[x], [y]] = state.data;
        (
            independent_value(x, y),
            Mat {
                data: [[-2.0 * x], [-2.0 * y]],
            },
        )
    }
}

fn independent_value(x: f64, y: f64) -> f64 {
    1.0 - x * x - y * y
}

fn sample() -> ColVec<2> {
    Mat {
        data: [[SAMPLE_X], [SAMPLE_Y]],
    }
}

fn shifted(origin: &ColVec<2>, direction: [f64; 2], scale: f64) -> ColVec<2> {
    Mat {
        data: [
            [origin.data[0][0] + scale * direction[0]],
            [origin.data[1][0] + scale * direction[1]],
        ],
    }
}

fn probe(origin: &ColVec<2>, direction: [f64; 2]) -> f64 {
    let plus = shifted(origin, direction, STEP);
    let minus = shifted(origin, direction, -STEP);
    let hp = independent_value(plus.data[0][0], plus.data[1][0]);
    let hm = independent_value(minus.data[0][0], minus.data[1][0]);
    (hp - hm) / (2.0 * STEP)
}

fn directional(gradient: &ColVec<2>, direction: [f64; 2]) -> f64 {
    gradient.data[0][0] * direction[0] + gradient.data[1][0] * direction[1]
}

fn matches_probes(origin: &ColVec<2>, gradient: &ColVec<2>) -> bool {
    for direction in [AXES[0], AXES[1], MIXED] {
        let expected = probe(origin, direction);
        let actual = directional(gradient, direction);
        if (actual - expected).abs() > MATCH_TOL {
            return false;
        }
    }
    true
}

struct WrongDisk {
    transpose: bool,
}

impl BarrierConstraint<2> for WrongDisk {
    fn value_and_gradient(&self, state: &ColVec<2>) -> (f64, ColVec<2>) {
        let (value, gradient) = Disk.value_and_gradient(state);
        let [[gx], [gy]] = gradient.data;
        let gradient = if self.transpose {
            Mat { data: [[gy], [gx]] }
        } else {
            Mat {
                data: [[-gx], [-gy]],
            }
        };
        (value, gradient)
    }
}

struct CountingPlanar {
    calls: Cell<usize>,
}

impl ControlAffineSystem<2, 2> for CountingPlanar {
    fn drift(&self, _: &ColVec<2>) -> ColVec<2> {
        self.calls.set(self.calls.get() + 1);
        Mat {
            data: [[0.0], [0.0]],
        }
    }

    fn actuation(&self, _: &ColVec<2>) -> Mat<2, 2> {
        self.calls.set(self.calls.get() + 1);
        Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        }
    }
}

fn assemble_after_probes(
    system: &CountingPlanar,
    barrier: &impl BarrierConstraint<2>,
    origin: &ColVec<2>,
) -> Option<Result<Option<BarrierRow<2>>, LieError>> {
    let (_, gradient) = evaluate_barrier(barrier, origin).ok()?;
    if !matches_probes(origin, &gradient) {
        return None;
    }
    Some(first_order_row(system, barrier, origin, |h| h))
}

#[test]
fn curved_disk_matches_the_independent_value() {
    let origin = sample();
    let (value, gradient) = evaluate_barrier(&Disk, &origin).unwrap();
    assert_eq!(value, independent_value(SAMPLE_X, SAMPLE_Y));
    assert_eq!(gradient.data, [[-1.0], [-0.5]]);
}

#[test]
fn axis_derivatives_match_independent_probes() {
    let origin = sample();
    let (_, gradient) = evaluate_barrier(&Disk, &origin).unwrap();
    for direction in AXES {
        let expected = probe(&origin, direction);
        let actual = directional(&gradient, direction);
        assert!(
            (actual - expected).abs() <= MATCH_TOL,
            "state=({SAMPLE_X}, {SAMPLE_Y}), direction={direction:?}, analytic={actual}, probe={expected}"
        );
    }
}

#[test]
fn mixed_derivative_matches_independent_probe() {
    let origin = sample();
    let (_, gradient) = evaluate_barrier(&Disk, &origin).unwrap();
    let expected = probe(&origin, MIXED);
    let actual = directional(&gradient, MIXED);
    assert!(
        (actual - expected).abs() <= MATCH_TOL,
        "state=({SAMPLE_X}, {SAMPLE_Y}), direction={MIXED:?}, analytic={actual}, probe={expected}"
    );
}

#[test]
fn transposed_or_sign_reversed_gradient_fails_the_probe_check() {
    let origin = sample();
    for transpose in [true, false] {
        let barrier = WrongDisk { transpose };
        let (_, gradient) = evaluate_barrier(&barrier, &origin).unwrap();
        assert!(
            !matches_probes(&origin, &gradient),
            "state=({SAMPLE_X}, {SAMPLE_Y}), transpose={transpose}, gradient={gradient:?}"
        );
        let system = CountingPlanar {
            calls: Cell::new(0),
        };
        assert!(assemble_after_probes(&system, &barrier, &origin).is_none());
        assert_eq!(system.calls.get(), 0);
    }
}

#[test]
fn matching_gradient_assembles_the_first_order_row() {
    let origin = sample();
    let system = CountingPlanar {
        calls: Cell::new(0),
    };
    let assembled = assemble_after_probes(&system, &Disk, &origin);
    assert!(assembled.unwrap().unwrap().is_some());
    assert!(system.calls.get() > 0);
}
