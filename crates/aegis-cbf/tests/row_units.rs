use aegis_cbf::row_units::{normalize_row, UnitRow};
use aegis_linalg::Mat;

// Powers of two, so every scaled input is exact.
const SCALES: [f64; 3] = [1.0, 4.0, 0.25];

fn scaled(factor: f64) -> UnitRow<2> {
    let a = Mat {
        data: [[3.0 * factor, 4.0 * factor]],
    };
    normalize_row(&a, 10.0 * factor).unwrap()
}

#[test]
fn positive_scaling_keeps_the_admissible_set() {
    for factor in SCALES {
        let unit = scaled(factor);
        assert_eq!(unit.a.data, [[0.6, 0.8]]);
        assert_eq!(unit.b, 2.0);
        assert_eq!(unit.scale, 5.0 * factor);
    }
}
