use aegis_linalg::{ldlt, Ldlt, Mat};

fn assert_reconstructs<const N: usize>(matrix: &Mat<N, N>, factors: &Ldlt<N>, eps: f64) {
    let lower = &factors.lower().data;
    let diagonal = &factors.diagonal().data;
    assert_eq!(factors.damping(), eps);
    for (row, (left, original)) in lower.iter().zip(&matrix.data).enumerate() {
        assert_eq!(left[row], 1.0);
        assert!(left[row + 1..].iter().all(|&entry| entry == 0.0));
        for (column, (right, &entry)) in lower.iter().zip(original).enumerate() {
            let mut recovered = 0.0;
            for (index, &[d]) in diagonal.iter().enumerate() {
                recovered += left[index] * right[index] * d;
            }
            let expected = if row == column { entry + eps } else { entry };
            assert!((recovered - expected).abs() < 1e-12);
        }
    }
}

#[test]
fn strict_factor_reconstructs_spd_matrix() {
    let data = [[4.0, 2.0], [2.0, 3.0]];
    let matrix = Mat { data };
    let factors = ldlt(&matrix).unwrap();
    assert_eq!(factors.lower().data[1][0], 0.5);
    assert_eq!(factors.diagonal().data, [[4.0], [2.0]]);
    assert_reconstructs(&matrix, &factors, 0.0);
}
