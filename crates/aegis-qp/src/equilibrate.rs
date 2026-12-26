use crate::{problem::is_finite, QpProblem};
use aegis_linalg::{AegisError, ColVec};

/// A problem rescaled by powers of two, with the scales that undo it.
///
/// The variables are `z = D y` and row `i` of `A z <= b` is multiplied by
/// `E[i]`, for diagonal scales `D` and `E`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Equilibrated<const N: usize, const M: usize> {
    problem: QpProblem<N, M>,
    variables: [f64; N],
    rows: [f64; M],
}

impl<const N: usize, const M: usize> Equilibrated<N, M> {
    /// The problem to solve in scaled units.
    pub fn problem(&self) -> &QpProblem<N, M> {
        &self.problem
    }

    /// The diagonal of `D`.
    pub fn variable_scales(&self) -> &[f64; N] {
        &self.variables
    }

    /// The diagonal of `E`, one for unpopulated rows.
    pub fn row_scales(&self) -> &[f64; M] {
        &self.rows
    }

    /// Maps a scaled primal estimate `y` to `z = D y` in original units.
    pub fn original_primal(&self, y: &ColVec<N>) -> Result<ColVec<N>, AegisError> {
        unscaled(y, &self.variables)
    }

    /// Maps multipliers of the scaled rows to the original rows.
    pub fn original_multipliers(&self, scaled: &ColVec<M>) -> Result<ColVec<M>, AegisError> {
        unscaled(scaled, &self.rows)
    }
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Brings each positive diagonal entry of `H` into `[1, 4)`, then the
    /// largest coefficient of each populated row into `[1, 2)`.
    ///
    /// Other diagonal entries and all-zero rows keep scale one. Returns `NonFiniteInput` when a
    /// scaled coefficient cannot be represented exactly.
    ///
    /// A row whose largest coefficient is below `2^-1023` is the exception. It is multiplied by
    /// `2^1023`, the largest finite power of two, and that coefficient lands in `[2^-51, 1)`.
    ///
    /// A row whose largest coefficient is at or above `2^1023` is the other exception. It is
    /// multiplied by `2^-1022`, the smallest normal power of two, and that coefficient lands in
    /// `[2, 4)`.
    ///
    /// A subnormal diagonal gives its variable a scale of up to `2^537`. A problem with a
    /// linear term or row coefficient of that variable which overflows under this scale is
    /// refused with `NonFiniteInput`; the scale is not reduced to fit it.
    pub fn equilibrate(&self) -> Result<Equilibrated<N, M>, AegisError> {
        self.validate()?;
        let mut problem = *self;
        let mut variables = [1.0; N];
        for (i, scale) in variables.iter_mut().enumerate() {
            let diagonal = self.h.data[i][i];
            if diagonal > 0.0 {
                *scale = power_of_two(-exponent(diagonal).div_euclid(2));
            }
        }
        for (row, &left) in problem.h.data.iter_mut().zip(&variables) {
            for (value, &right) in row.iter_mut().zip(&variables) {
                *value = scaled(scaled(*value, left)?, right)?;
            }
        }
        for ([value], &scale) in problem.c.data.iter_mut().zip(&variables) {
            *value = scaled(*value, scale)?;
        }
        let mut rows = [1.0; M];
        let populated = problem.a.data.iter_mut().zip(&mut problem.b.data);
        for ((row, [bound]), scale) in populated.zip(&mut rows).take(self.active_rows) {
            for (value, &right) in row.iter_mut().zip(&variables) {
                *value = scaled(*value, right)?;
            }
            let norm = row.iter().fold(0.0_f64, |max, a| max.max(a.abs()));
            if norm > 0.0 {
                *scale = power_of_two((-exponent(norm)).clamp(-1022, 1023));
            }
            for value in row.iter_mut() {
                *value = scaled(*value, *scale)?;
            }
            *bound = scaled(*bound, *scale)?;
        }
        Ok(Equilibrated {
            problem,
            variables,
            rows,
        })
    }
}

fn unscaled<const R: usize>(
    estimate: &ColVec<R>,
    scales: &[f64; R],
) -> Result<ColVec<R>, AegisError> {
    let mut original = *estimate;
    for ([value], &scale) in original.data.iter_mut().zip(scales) {
        *value *= scale;
    }
    if !is_finite(&original) {
        return Err(AegisError::NonFiniteInput);
    }
    Ok(original)
}

/// The binary exponent of a finite nonzero value, subnormal values included.
fn exponent(value: f64) -> i32 {
    let bits = value.to_bits();
    match ((bits >> 52) & 0x7ff) as i32 {
        // A subnormal is its mantissa times 2^-1074.
        0 => -1074 + (bits & ((1 << 52) - 1)).ilog2() as i32,
        biased => biased - 1023,
    }
}

fn power_of_two(exponent: i32) -> f64 {
    f64::from_bits(((1023 + exponent) as u64) << 52)
}

/// Multiplies by a power of two, refusing overflow and lost low bits.
fn scaled(value: f64, scale: f64) -> Result<f64, AegisError> {
    let product = value * scale;
    if !product.is_finite() || product / scale != value {
        return Err(AegisError::NonFiniteInput);
    }
    Ok(product)
}
