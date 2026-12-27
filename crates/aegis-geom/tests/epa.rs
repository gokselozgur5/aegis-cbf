use aegis_geom::{epa_penetration, EpaOutcome, OrientedBox};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn cube(center: ColVec<3>) -> OrientedBox {
    OrientedBox {
        center,
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5; 3],
    }
}

#[test]
fn offset_boxes_give_the_separating_translation_in_both_orders() {
    let (left, right) = (cube(vec3(0.0, 0.0, 0.0)), cube(vec3(0.75, 0.25, 0.125)));
    for (a, b, x) in [(&left, &right, 1.0), (&right, &left, -1.0)] {
        let outcome = epa_penetration::<64, 124, _, _>(a, b, 64).unwrap();
        let EpaOutcome::Penetrating { depth, normal } = outcome else {
            panic!("{outcome:?}");
        };
        assert!((depth - 0.25).abs() < 1e-9, "{depth}");
        for ([got], want) in normal.data.iter().zip([x, 0.0, 0.0]) {
            assert!((got - want).abs() < 1e-9, "{normal:?}");
        }
    }
    let far = cube(vec3(1.5, 0.0, 0.0));
    let outcome = epa_penetration::<64, 124, _, _>(&left, &far, 64);
    assert_eq!(outcome, Ok(EpaOutcome::Separated));
}
