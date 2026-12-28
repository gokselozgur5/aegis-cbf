//! Cost of convex queries over hulls of 4, 8 and 16 vertices.

use aegis_geom::{gjk_distance, GjkOutcome, Hull, OrientedBox, Polytope};
use aegis_geom::{SupportError, SupportWitness, SupportWitnessMap};
use aegis_linalg::{ColVec, Mat};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;
use std::time::Instant;

const SAMPLES: usize = 1000;
/// Faces of a closed triangle mesh over sixteen vertices.
const FACES: usize = 28;

thread_local! {
    static MEASURING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every request is forwarded unchanged to `System`.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if MEASURING.get() {
            ALLOCATIONS.set(ALLOCATIONS.get() + 1);
        }
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        System.dealloc(pointer, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Allocation requests made by this thread while `work` runs.
fn allocations(work: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.get();
    MEASURING.set(true);
    work();
    MEASURING.set(false);
    ALLOCATIONS.get() - before
}

/// Hull placements against the box: separating gap, negative when overlapping.
const GAPS: [f64; 3] = [1.0, 0.0, -0.1];

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

/// A regular tetrahedron for four vertices, else a spiral over a sphere.
fn hull<const N: usize>(gap: f64) -> Hull<N> {
    let vertices: [ColVec<3>; N] = core::array::from_fn(|i| {
        if N == 4 {
            let sign = |minus: bool| if minus { -0.25 } else { 0.25 };
            return vec3(sign(i >= 2), sign(i % 2 == 1), sign(i == 1 || i == 2));
        }
        let z = 1.0 - (2 * i + 1) as f64 / N as f64;
        let (sin, cos) = (2.4 * i as f64).sin_cos();
        let ring = 0.4 * (1.0 - z * z).sqrt();
        vec3(ring * cos, ring * sin, 0.4 * z)
    });
    // Puts the lowest x exactly `gap` beyond the box face at x = 0.5.
    let lowest = vertices
        .iter()
        .fold(f64::MAX, |low, v| low.min(v.data[0][0]));
    let shift = 0.5 + gap - lowest;
    Hull {
        vertices: vertices.map(|v| vec3(v.data[0][0] + shift, v.data[1][0], v.data[2][0])),
        count: N,
    }
}

fn expected(gap: f64, outcome: GjkOutcome) -> bool {
    match outcome {
        GjkOutcome::Separated { distance, .. } => gap > 0.0 && (distance - gap).abs() <= 1e-9,
        GjkOutcome::Touching { .. } => gap <= 0.0,
        GjkOutcome::Unresolved(_) => false,
    }
}

/// Forwards to a shape and counts the support requests it receives.
struct Counted<'a, S>(&'a S, Cell<usize>);

impl<S: SupportWitnessMap> SupportWitnessMap for Counted<'_, S> {
    fn support_witness(&self, direction: &ColVec<3>) -> Result<SupportWitness, SupportError> {
        self.1.set(self.1.get() + 1);
        self.0.support_witness(direction)
    }
}

/// Most live faces while a polytope grows over the hull vertices one by one.
fn most_faces<const N: usize>(vertices: &[ColVec<3>; N]) -> usize {
    let first = core::array::from_fn(|i| vertices[i]);
    let mut body = Polytope::<N, FACES>::from_tetrahedron(first).unwrap();
    let mut most = body.faces().len();
    for &vertex in &vertices[4..] {
        body.expand(vertex).unwrap();
        most = most.max(body.faces().len());
    }
    most
}

/// Prints the smallest, median and largest time of `SAMPLES` single solves.
fn report_times<const N: usize>(body: &Hull<N>, cube: &OrientedBox, gap: f64) {
    let mut times = [0_u64; SAMPLES];
    for time in &mut times {
        let start = Instant::now();
        black_box(&gjk_distance(black_box(body), black_box(cube), 64));
        *time = u64::try_from(start.elapsed().as_nanos()).unwrap();
    }
    times.sort_unstable();
    let [least, median, most] = [times[0], times[SAMPLES / 2], times[SAMPLES - 1]];
    println!("{N} vertices, gap {gap}: min {least} ns, median {median} ns, max {most} ns");
}

fn measure<const N: usize>() {
    let cube = OrientedBox {
        center: vec3(0.0, 0.0, 0.0),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5; 3],
    };
    let mut most_calls = 0;
    for gap in GAPS {
        let body = hull::<N>(gap);
        let mut matched = 0;
        let heap = allocations(|| {
            for _ in 0..SAMPLES {
                let left = Counted(black_box(&body), Cell::new(0));
                let right = Counted(black_box(&cube), Cell::new(0));
                let outcome = gjk_distance(&left, &right, 64);
                most_calls = most_calls.max(left.1.get() + right.1.get());
                matched += usize::from(outcome.is_ok_and(|o| expected(gap, o)));
            }
        });
        assert_eq!((matched, heap), (SAMPLES, 0), "{N} vertices, gap {gap}");
        report_times(&body, &cube, gap);
    }
    assert!(
        most_calls <= N + 8,
        "{N} vertices: {most_calls} support calls in one solve"
    );
    let shape = hull::<N>(GAPS[0]);
    let mut faces = 0;
    let mut full = 0;
    let heap = allocations(|| {
        for _ in 0..SAMPLES {
            let most = most_faces(black_box(&shape.vertices));
            faces = faces.max(most);
            full += usize::from(most == 2 * N - 4);
        }
    });
    assert_eq!((full, heap), (SAMPLES, 0), "{N} vertices: full growths");
    assert!(faces <= FACES, "{N} vertices: {faces} faces");
    assert_eq!(faces, 2 * N - 4, "{N} vertices: live faces");
    println!("{N} vertices: most support calls {most_calls}, most live faces {faces}");
}

#[test]
fn hull_queries_stay_bounded_and_allocation_free() {
    assert_eq!(allocations(|| drop(black_box(Box::new(0_u8)))), 1);
    let debug = cfg!(debug_assertions);
    println!(
        "target {}-{}, debug assertions {debug}, {SAMPLES} samples per placement, warm-up 0",
        std::env::consts::ARCH,
        std::env::consts::OS
    );
    measure::<4>();
    measure::<8>();
    measure::<16>();
}
