use aegis_geom::{order_horizon, Polytope, PolytopeError};
use aegis_linalg::{ColVec, Mat};

const BROKEN: Result<(), PolytopeError> = Err(PolytopeError::InconsistentSurface);

fn point(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn tetrahedron<const F: usize>() -> Result<Polytope<5, F>, PolytopeError> {
    Polytope::from_tetrahedron([
        point(0.0, 0.0, 0.0),
        point(1.0, 0.0, 0.0),
        point(0.0, 1.0, 0.0),
        point(0.0, 0.0, 1.0),
    ])
}

#[test]
fn any_input_order_gives_the_oriented_cycle() {
    let [a, b, c] = [(0, 1), (1, 2), (2, 0)];
    let orders = [
        [a, b, c],
        [a, c, b],
        [b, a, c],
        [b, c, a],
        [c, a, b],
        [c, b, a],
    ];
    for mut edges in orders {
        let first = edges[0];
        assert_eq!(order_horizon(&mut edges), Ok(()));
        assert_eq!(edges[0], first);
        for (index, &(from, to)) in edges.iter().enumerate() {
            assert_eq!(to, (from + 1) % 3);
            assert_eq!(edges[(index + 1) % 3].0, to);
        }
    }
}

#[test]
fn two_loops_are_refused() {
    let mut edges = [(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3)];
    assert_eq!(order_horizon(&mut edges), BROKEN);
}

#[test]
fn repeated_edges_and_open_chains_are_refused() {
    assert_eq!(order_horizon(&mut [(0, 1), (0, 1), (1, 0)]), BROKEN);
    assert_eq!(order_horizon(&mut [(0, 1), (1, 2)]), BROKEN);
    assert_eq!(order_horizon(&mut [(0, 1), (1, 2), (2, 3)]), BROKEN);
    assert_eq!(order_horizon(&mut []), BROKEN);
    assert_eq!(order_horizon(&mut [(0, 1), (1, 0)]), BROKEN);
}

#[test]
fn a_loop_touching_itself_is_refused() {
    let mut edges = [(0, 1), (1, 2), (2, 0), (0, 3), (3, 4), (4, 0)];
    assert_eq!(order_horizon(&mut edges), BROKEN);
}

#[test]
fn one_visible_face_is_replaced_by_three() -> Result<(), PolytopeError> {
    let mut body = tetrahedron::<8>()?;
    body.expand(point(0.4, 0.4, 0.4))?;
    let faces = body.faces();
    let new = faces.iter().filter(|face| face.vertices.contains(&4));
    assert_eq!((faces.len(), new.count()), (6, 3));
    Ok(())
}

#[test]
fn three_visible_faces_leave_four() -> Result<(), PolytopeError> {
    let mut body = tetrahedron::<8>()?;
    body.expand(point(-1.0, -1.0, -1.0))?;
    let faces = body.faces();
    let new = faces.iter().filter(|face| face.vertices.contains(&4));
    assert_eq!((faces.len(), new.count()), (4, 3));
    Ok(())
}

#[test]
fn a_refused_expansion_changes_nothing() -> Result<(), PolytopeError> {
    let mut body = tetrahedron::<5>()?;
    let before = body;
    let refusals = [
        (point(0.1, 0.1, 0.1), PolytopeError::PointNotOutside),
        (point(0.4, 0.4, 0.4), PolytopeError::FaceCapacity),
    ];
    for (outside, refusal) in refusals {
        assert_eq!(body.expand(outside), Err(refusal));
        assert_eq!(body.vertices(), before.vertices());
        assert_eq!(body.faces(), before.faces());
    }
    Ok(())
}

#[test]
fn a_broken_horizon_is_refused_by_expand() -> Result<(), PolytopeError> {
    let mut body = Polytope::<6, 8>::from_tetrahedron([
        point(1.0, 0.999999, -1.000001),
        point(-0.999998, 0.0, -1.0),
        point(1.000001, 0.0, -1.000001),
        point(0.999999, 2e-6, -1.000001),
    ])?;
    body.expand(point(-0.999999, 1.0, 0.0))?;
    let before = body;
    let refused = body.expand(point(-0.999999, 0.0, -1.0));
    assert_eq!(refused, BROKEN);
    assert_eq!(body, before);
    Ok(())
}
