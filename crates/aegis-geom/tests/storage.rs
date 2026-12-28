//! Heap use of bounded geometry queries, counted on the measuring thread.

use aegis_geom::{epa_penetration, gjk_distance, EpaOutcome, EpaStop, GjkOutcome};
use aegis_geom::{OrientedBox, Polytope, PolytopeError, Sphere};
use aegis_linalg::{ColVec, Mat};
use core::mem::size_of;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

const SAMPLES: usize = 1000;

thread_local! {
    // The test harness may allocate on its own threads while a sample runs.
    static MEASURING: Cell<bool> = const { Cell::new(false) };
    // Per thread, so that tests running side by side do not share a count.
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

#[test]
fn exhausted_slots_give_a_bounded_refusal() {
    let corners = [
        vec3(1.0, 1.0, 1.0),
        vec3(1.0, -1.0, -1.0),
        vec3(-1.0, 1.0, -1.0),
        vec3(-1.0, -1.0, 1.0),
    ];
    // Sees one face only, so the result needs five vertices and six faces.
    let outside = vec3(-1.0, -1.0, -1.0);

    let start = Polytope::<5, 4>::from_tetrahedron(corners).unwrap();
    let mut body = start;
    let mut refused = 0;
    let heap = allocations(|| {
        for _ in 0..SAMPLES {
            let result = body.expand(black_box(outside));
            refused += usize::from(result == Err(PolytopeError::FaceCapacity));
        }
    });
    assert_eq!((refused, heap), (SAMPLES, 0));
    assert_eq!((body.vertices().len(), body.faces().len()), (4, 4));
    assert_eq!(body, start);

    let mut full = Polytope::<5, 6>::from_tetrahedron(corners).unwrap();
    assert_eq!(full.expand(outside), Ok(()));
    assert_eq!((full.vertices().len(), full.faces().len()), (5, 6));
    let filled = full;
    let further = vec3(-2.0, -2.0, -2.0);
    let mut refused = 0;
    let heap = allocations(|| {
        for _ in 0..SAMPLES {
            let result = full.expand(black_box(further));
            refused += usize::from(result == Err(PolytopeError::VertexCapacity));
        }
    });
    assert_eq!((refused, heap), (SAMPLES, 0));
    assert_eq!(full, filled);
}

#[test]
fn penetration_query_does_not_allocate() {
    assert_eq!(allocations(|| drop(black_box(Box::new(0_u8)))), 1);

    let axes = Mat {
        data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };
    let cube = |center| OrientedBox {
        center,
        axes,
        half_extents: [1.0; 3],
    };
    let (left, right) = (cube(vec3(0.0, 0.0, 0.0)), cube(vec3(1.5, 0.5, 0.25)));
    let mut deep = 0;
    let success = allocations(|| {
        for _ in 0..SAMPLES {
            let result = epa_penetration::<64, 124, _, _>(black_box(&left), black_box(&right), 64);
            deep += usize::from(matches!(result, Ok(EpaOutcome::Penetrating { depth, .. })
                if (depth - 0.5).abs() <= 1e-9));
        }
    });
    assert_eq!((deep, success), (SAMPLES, 0));

    let ball = |x| Sphere {
        center: vec3(x, 0.0, 0.0),
        radius: 1.0,
    };
    let (left, right) = (ball(0.0), ball(1.0));
    let mut exhausted = 0;
    let failure = allocations(|| {
        for _ in 0..SAMPLES {
            let result = epa_penetration::<4, 4, _, _>(black_box(&left), black_box(&right), 64);
            let full = matches!(result, Ok(EpaOutcome::Unresolved { stop, .. })
                if stop == EpaStop::Capacity);
            exhausted += usize::from(full);
        }
    });
    assert_eq!((exhausted, failure), (SAMPLES, 0));

    // At its peak, an expansion holds the current polytope, its replacement,
    // the visibility flags and the horizon.
    let scratch = 2 * size_of::<Polytope<64, 124>>()
        + size_of::<[bool; 124]>()
        + size_of::<[(usize, usize); 124]>();
    println!("penetration query scratch {scratch} bytes");
    assert!(scratch <= 17_468, "query scratch grew to {scratch} bytes");
}
