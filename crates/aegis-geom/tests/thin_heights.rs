use aegis_geom::{Face, Polytope};
use aegis_linalg::{ColVec, Mat};

type Point = [i64; 3];
type Body = Polytope<16, 32>;

fn float(point: Point) -> ColVec<3> {
    Mat {
        data: point.map(|value| [value as f64]),
    }
}

/// Stored vertices are the integer inputs, so the cast back is exact.
fn exact(vertex: &ColVec<3>) -> [i128; 3] {
    vertex.data.map(|[value]| value as i128)
}

fn minus(a: [i128; 3], b: [i128; 3]) -> [i128; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(v: [i128; 3]) -> f64 {
    let [x, y, z] = v.map(|value| value as f64);
    x.hypot(y).hypot(z)
}

/// Checks every vertex over the exact plane of `face`; returns its sine.
fn check(body: &Body, face: &Face) -> f64 {
    let points = body.vertices().iter().map(exact);
    let largest = points.clone().flatten().map(i128::unsigned_abs).max();
    let [a, b, c] = face.vertices.map(|i| exact(&body.vertices()[i]));
    let (u, v) = (minus(b, a), minus(c, a));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let mut edges = [norm(u), norm(v), norm(minus(c, b))];
    edges.sort_unstable_by(f64::total_cmp);
    let sine = norm(n) / (edges[1] * edges[2]);
    let bound = 32.0 * f64::EPSILON / sine * largest.unwrap() as f64;
    for p in points {
        let d = minus(p, a);
        let height = (n[0] * d[0] + n[1] * d[1] + n[2] * d[2]) as f64 / norm(n);
        assert!(height <= bound, "height {height} > {bound}, sine {sine}");
    }
    sine
}

/// Smallest face sine seen, after checking all faces against all vertices.
fn check_all(body: &Body) -> f64 {
    let sines = body.faces().iter().map(|face| check(body, face));
    sines.fold(1.0, f64::min)
}

/// Lattice point near the middle of `face`, one unit off along one axis.
fn beside(body: &Body, face: &Face, step: i64) -> Point {
    let [a, b, c] = face.vertices.map(|i| exact(&body.vertices()[i]));
    let mut point = [0, 1, 2].map(|k| ((a[k] + b[k] + c[k]) / 3) as i64);
    let normal = face.normal.data.map(|[value]| value);
    let axis = (0..3).max_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs()));
    let axis = axis.unwrap();
    point[axis] += if normal[axis] < 0.0 { -step } else { step };
    point
}

/// Expands by points beside each face; returns accepted steps and least sine.
fn grow(mut body: Body) -> (usize, f64) {
    let (mut accepted, mut least) = (0, check_all(&body));
    for round in 0..3 {
        for index in 0..body.faces().len() {
            for step in [1, -1] {
                let Some(face) = body.faces().get(index) else {
                    continue;
                };
                let point = beside(&body, face, step * (1 + round));
                if body.expand(float(point)).is_ok() {
                    accepted += 1;
                    least = least.min(check_all(&body));
                }
            }
        }
    }
    (accepted, least)
}
