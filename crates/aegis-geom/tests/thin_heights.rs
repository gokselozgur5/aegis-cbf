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
    // First term: height certify counts as zero; second: stored normal error.
    let allowed = 2.0 * 3.0_f64.sqrt() * 1e-12 + 32.0 * f64::EPSILON / sine;
    let bound = allowed * largest.unwrap() as f64;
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

/// Runs a base of corner sine near `thin * 3e-11` under near and far apexes.
///
/// `third` places the third corner: 4 makes a needle, 2 a flat cap.
fn run(third: i64, thin: i64) -> (usize, f64) {
    // A thin flat cap is only accepted when its long edge has few bits.
    let u = if third == 2 {
        [1 << 37, 1 << 35, 1 << 34]
    } else {
        [1 << 37, (1 << 37) / 3, (1 << 37) / 7]
    };
    let w = [-thin, 2 * thin, 3 * thin];
    let at = |i: i64, j: i64, z: i64| {
        let mut point = [0, 1, 2].map(|k| (i - 2) * u[k] + j * w[k]);
        point[2] += z;
        point
    };
    let (mut accepted, mut least) = (0, 1.0_f64);
    for height in [1, -1, 1 << 20, 1 << 38] {
        let points = [at(0, 0, 0), at(4, 0, 0), at(third, 4, 0), at(2, 1, height)];
        let Ok(mut body) = Body::from_tetrahedron(points.map(float)) else {
            continue;
        };
        for point in [at(2, 1, -1), at(2, 1, 1), at(5, 1, 1), at(-1, 1, -1)] {
            if body.expand(float(point)).is_ok() {
                accepted += 1;
                least = least.min(check_all(&body));
            }
        }
        let (more, sine) = grow(body);
        (accepted, least) = (accepted + more, least.min(sine));
    }
    (accepted, least)
}

#[test]
fn exact_heights_stay_within_the_bound_on_thin_faces() {
    for third in [4, 2] {
        for (thin, limit) in [(40_000, 1e-5), (4, 1e-9)] {
            let (accepted, least) = run(third, thin);
            println!("third {third} thin {thin}: {accepted} steps, sine {least:e}");
            assert!(accepted > 0, "no accepted step");
            assert!(least < limit, "no thin face: {least:e}");
        }
    }
}

/// The stored normal of the thin face is off by more than the zero height.
#[test]
fn a_vertex_above_a_thin_face_needs_the_normal_error_term() {
    let (a, c) = ([-5254764867, -224870990641, 211667297929], [391, 91, 107]);
    let below = [-92801460850, 178487606199, 187317716789];
    let base = [a, a.map(|value: i64| -value), c, below];
    let mut body = Body::from_tetrahedron(base.map(float)).unwrap();
    let far = [-258696497872, -60410600615, -70601273885];
    assert_eq!(body.expand(float(far)), Ok(()));
    assert!(check_all(&body) < 1e-8);
}
