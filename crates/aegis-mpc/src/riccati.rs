use aegis_linalg::{ldlt, AegisError, ColVec, Mat};

pub(crate) fn backward_step<const NX: usize, const NU: usize>(
    a: &Mat<NX, NX>,
    b: &Mat<NX, NU>,
    q: &mut Mat<NX, NX>,
    mut r: Mat<NU, NU>,
    next: &Mat<NX, NX>,
    gain: &mut Mat<NU, NX>,
) -> Result<(), AegisError> {
    let bt = b.transpose()?;
    let pa = next.matmul(a)?;
    add_lower(&mut r, &bt.matmul(&next.matmul(b)?)?)?;
    let factor = ldlt(&r)?;
    let coupling = bt.matmul(&pa)?;
    for column in 0..NX {
        let rhs = ColVec {
            data: coupling.data.map(|row| [-row[column]]),
        };
        let solution = factor.solve(&rhs)?;
        for (row, [value]) in gain.data.iter_mut().zip(solution.data) {
            row[column] = value;
        }
    }

    // P = Q + A^T P_next A + (B^T P_next A)^T K.
    add_lower(q, &a.transpose()?.matmul(&pa)?)?;
    add_lower(q, &coupling.transpose()?.matmul(gain)?)
}

// Evaluate one triangle of a mathematically symmetric sum and mirror it.
fn add_lower<const N: usize>(total: &mut Mat<N, N>, term: &Mat<N, N>) -> Result<(), AegisError> {
    for row in 0..N {
        for column in 0..=row {
            let value = total.data[row][column] + term.data[row][column];
            if !value.is_finite() {
                return Err(AegisError::NonFiniteInput);
            }
            total.data[row][column] = value;
            total.data[column][row] = value;
        }
    }
    Ok(())
}
