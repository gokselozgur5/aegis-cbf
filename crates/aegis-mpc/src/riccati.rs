use aegis_linalg::{ldlt, AegisError, ColVec, Mat};

pub(crate) fn backward_step<const NX: usize, const NU: usize>(
    a: &Mat<NX, NX>,
    b: &Mat<NX, NU>,
    q: &mut Mat<NX, NX>,
    r: Mat<NU, NU>,
    next: &Mat<NX, NX>,
    gain: &mut Mat<NU, NX>,
) -> Result<(), AegisError> {
    let bt = b.transpose()?;
    let pa = next.matmul(a)?;
    let mut control_block = r;
    add_lower(&mut control_block, &bt.matmul(&next.matmul(b)?)?)?;
    let factor = ldlt(&control_block)?;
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

    // Evaluate the cost under the computed feedback to avoid Schur subtraction.
    let mut closed_loop = b.matmul(gain)?;
    for (row, dynamics) in closed_loop.data.iter_mut().zip(&a.data) {
        for (entry, coefficient) in row.iter_mut().zip(dynamics) {
            *entry += coefficient;
        }
    }
    let closed_loop_t = closed_loop.transpose()?;
    add_lower(q, &closed_loop_t.matmul(&next.matmul(&closed_loop)?)?)?;
    add_lower(q, &gain.transpose()?.matmul(&r.matmul(gain)?)?)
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
