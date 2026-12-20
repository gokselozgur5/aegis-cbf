use aegis_envelopes::local::{
    advance, decide, snapshot, Body, DecisionStatus, LocalConfig, Snapshot,
};

const N: usize = 8;
const M: usize = 16;
const SCALE: f64 = 2.0;
const STEPS: usize = 600;
const RADIUS: f64 = 0.3;

fn dist(left: [f64; 3], right: [f64; 3]) -> f64 {
    ((left[0] - right[0]).powi(2) + (left[1] - right[1]).powi(2) + (left[2] - right[2]).powi(2))
        .sqrt()
}

fn antipode(position: [f64; 3]) -> [f64; 3] {
    [-position[0], -position[1], -position[2]]
}

fn cube_starts() -> [Body; N] {
    let mut bodies = [Body {
        id: 0,
        position: [0.0; 3],
        velocity: [0.0; 3],
        weight: 1.0,
    }; N];
    let mut slot = 0;
    for x in [-SCALE, SCALE] {
        for y in [-SCALE, SCALE] {
            for z in [-SCALE, SCALE] {
                bodies[slot] = Body {
                    id: (slot as u32) + 1,
                    position: [x, y, z],
                    velocity: [0.0; 3],
                    weight: 1.0,
                };
                slot += 1;
            }
        }
    }
    bodies
}

#[test]
fn cube_fixture_is_three_dimensional_and_antipodal() {
    let starts = cube_starts();
    assert_eq!(starts.len(), N);
    for body in starts {
        assert!(body.position.iter().any(|value| *value != 0.0));
        assert_eq!(antipode(antipode(body.position)), body.position);
        assert!(dist(body.position, antipode(body.position)) > 0.0);
        assert!(body.position[2] != 0.0);
    }
}

fn min_separation(bodies: &[Body; N]) -> f64 {
    let mut best = f64::INFINITY;
    for i in 0..N {
        for j in (i + 1)..N {
            best = best.min(dist(bodies[i].position, bodies[j].position));
        }
    }
    best
}

fn remaining(bodies: &[Body; N], goals: &[[f64; 3]; N]) -> f64 {
    let mut worst = 0.0;
    for index in 0..N {
        worst = f64::max(worst, dist(bodies[index].position, goals[index]));
    }
    worst
}

#[test]
fn independent_metrics_match_the_cube_geometry() {
    let starts = cube_starts();
    let mut goals = [[0.0; 3]; N];
    for (index, body) in starts.iter().enumerate() {
        goals[index] = antipode(body.position);
    }
    assert_eq!(min_separation(&starts), 4.0);
    assert_eq!(remaining(&starts, &goals), 4.0 * 3.0_f64.sqrt());
}

fn bodies_of(snap: &Snapshot<N>) -> [Body; N] {
    let mut bodies = cube_starts();
    for (index, slot) in bodies.iter_mut().enumerate() {
        *slot = snap.body(index).expect("snapshot holds eight bodies");
    }
    bodies
}

fn seed_nominal(snap: Snapshot<N>, goals: &[[f64; 3]; N]) -> Snapshot<N> {
    let mut bodies = bodies_of(&snap);
    for body in &mut bodies {
        let goal = antipode_goal(goals, body.id);
        let delta = [
            goal[0] - body.position[0],
            goal[1] - body.position[1],
            goal[2] - body.position[2],
        ];
        let norm = dist(goal, body.position);
        body.velocity = if norm > 1e-12 {
            let scale = 1.0_f64.min(norm) / norm;
            [delta[0] * scale, delta[1] * scale, delta[2] * scale]
        } else {
            [0.0; 3]
        };
    }
    snapshot::<N>(&bodies).expect("seeded cube stays finite")
}

fn antipode_goal(goals: &[[f64; 3]; N], id: u32) -> [f64; 3] {
    goals[(id as usize) - 1]
}

#[test]
fn seeded_snapshot_keeps_eight_bodies() {
    let starts = cube_starts();
    let goals = starts.map(|body| antipode(body.position));
    let snap = seed_nominal(snapshot::<N>(&starts).unwrap(), &goals);
    assert_eq!(snap.count(), N);
}

fn config() -> LocalConfig {
    LocalConfig {
        radius: RADIUS,
        alpha: 1.0,
        dt: 0.05,
        lower: [-2.0; 3],
        upper: [2.0; 3],
        max_iter: 128,
    }
}

struct Report {
    min_separation: f64,
    remaining: f64,
}

#[test]
fn local_config_uses_the_cube_collision_radius() {
    let report = Report {
        min_separation: config().radius,
        remaining: 0.0,
    };
    assert_eq!(report.min_separation, RADIUS);
    assert_eq!(report.remaining, 0.0);
    assert_eq!(config().max_iter, 128);
}

fn fail(step: usize, order: &[usize], detail: &str) -> ! {
    panic!("first failing input: step={step} order={order:?} {detail}");
}

fn simulate(order: &[usize]) -> Report {
    let starts = cube_starts();
    let goals = starts.map(|body| antipode(body.position));
    let mut snap = snapshot::<N>(&starts).expect("cube snapshot");
    let mut min_sep = f64::INFINITY;
    for step in 0..STEPS {
        snap = seed_nominal(snap, &goals);
        min_sep = min_sep.min(min_separation(&bodies_of(&snap)));
        let decisions = decide::<N, M>(&snap, order, config())
            .unwrap_or_else(|error| fail(step, order, &format!("decide {error:?}")));
        for index in 0..N {
            let decision = decisions.decision(index).expect("decision");
            if decision.status != DecisionStatus::Feasible {
                fail(step, order, &format!("infeasible id={}", decision.id));
            }
        }
        snap = advance(&snap, &decisions, config().dt)
            .unwrap_or_else(|error| fail(step, order, &format!("advance {error:?}")));
        min_sep = min_sep.min(min_separation(&bodies_of(&snap)));
    }
    Report {
        min_separation: min_sep,
        remaining: remaining(&bodies_of(&snap), &goals),
    }
}

#[test]
fn local_solve_rollout_returns_finite_metrics() {
    let report = simulate(&[0, 1, 2, 3, 4, 5, 6, 7]);
    assert!(report.min_separation.is_finite());
    assert!(report.remaining.is_finite());
}

#[test]
fn records_minimum_separation_and_completion_for_the_cube_exchange() {
    let report = simulate(&[0, 1, 2, 3, 4, 5, 6, 7]);
    assert!(
        report.min_separation >= RADIUS,
        "first failing input: min_separation={} radius={RADIUS}",
        report.min_separation
    );
    assert!(
        report.min_separation < 4.0,
        "first failing input: min_separation={} never left the initial gap",
        report.min_separation
    );
    assert!(
        report.remaining <= 1e-6,
        "first failing input: remaining={}",
        report.remaining
    );
}

#[test]
fn varied_orders_keep_zero_collisions_without_a_central_qp() {
    let manifest = include_str!("../Cargo.toml");
    assert!(
        !manifest.contains("aegis-qp"),
        "first failing input: crate manifest lists aegis-qp"
    );
    let orders: [&[usize]; 3] = [
        &[0, 1, 2, 3, 4, 5, 6, 7],
        &[7, 6, 5, 4, 3, 2, 1, 0],
        &[0, 2, 4, 6, 1, 3, 5, 7],
    ];
    for order in orders {
        let report = simulate(order);
        assert!(
            report.min_separation >= RADIUS,
            "first failing input: order={order:?} min_separation={}",
            report.min_separation
        );
        assert!(
            report.remaining <= 1e-6,
            "first failing input: order={order:?} remaining={}",
            report.remaining
        );
    }
}
