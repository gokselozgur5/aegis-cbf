//! Heap use of bounded geometry queries, counted on the measuring thread.

use aegis_geom::{gjk_distance, GjkOutcome, OrientedBox, Polytope, PolytopeError, Sphere};
use aegis_linalg::{ColVec, Mat};
use core::mem::size_of;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};

const SAMPLES: usize = 1000;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    // The test harness may allocate on its own threads while a sample runs.
    static MEASURING: Cell<bool> = const { Cell::new(false) };
}

struct Counting;

// SAFETY: every request is forwarded unchanged to `System`.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if MEASURING.get() {
            ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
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
    let before = ALLOCATIONS.load(Ordering::SeqCst);
    MEASURING.set(true);
    work();
    MEASURING.set(false);
    ALLOCATIONS.load(Ordering::SeqCst) - before
}

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

#[test]
fn bounded_queries_do_not_allocate() {
    // Positive control: a counter that sees nothing would pass vacuously.
    assert_eq!(allocations(|| drop(black_box(Box::new(0_u8)))), 1);

    let cube = OrientedBox {
        center: vec3(0.0, 0.0, 0.0),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [1.0; 3],
    };
    let sphere = Sphere {
        center: vec3(2.5, 0.0, 0.0),
        radius: 1.0,
    };
    let mut separated = 0;
    let success = allocations(|| {
        for _ in 0..SAMPLES {
            let outcome = gjk_distance(black_box(&cube), black_box(&sphere), 64);
            separated += usize::from(matches!(outcome, Ok(GjkOutcome::Separated { .. })));
        }
    });
    assert_eq!((separated, success), (SAMPLES, 0));

    let corners = [
        vec3(1.0, 1.0, 1.0),
        vec3(1.0, -1.0, -1.0),
        vec3(-1.0, 1.0, -1.0),
        vec3(-1.0, -1.0, 1.0),
    ];
    let outside = vec3(-1.0, -1.0, -1.0);
    let mut refused = 0;
    let failure = allocations(|| {
        for _ in 0..SAMPLES {
            let body = Polytope::<4, 8>::from_tetrahedron(black_box(corners));
            let result = body.map(|mut body| body.expand(black_box(outside)));
            refused += usize::from(result == Ok(Err(PolytopeError::VertexCapacity)));
        }
    });
    assert_eq!((refused, failure), (SAMPLES, 0));

    let small = size_of::<Polytope<4, 8>>();
    let large = size_of::<Polytope<64, 124>>();
    println!(
        "target {}-{}, warm-up 0, samples {SAMPLES} per path",
        std::env::consts::ARCH,
        std::env::consts::OS
    );
    println!("Polytope<4, 8> {small} bytes, Polytope<64, 124> {large} bytes");
    assert!(small <= 512, "Polytope<4, 8> grew to {small} bytes");
    assert!(large <= 7_680, "Polytope<64, 124> grew to {large} bytes");
}
