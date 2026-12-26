use crate::QpProblem;
use aegis_linalg::AegisError;

/// A problem rescaled by powers of two, with the scales that undo it.
///
/// The variables are `z = D y` for the diagonal variable scales `D`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Equilibrated<const N: usize, const M: usize> {
    problem: QpProblem<N, M>,
    variables: [f64; N],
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
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Brings each positive diagonal entry of `H` into `[1, 4)`.
    ///
    /// Other diagonal entries keep scale one. Returns `NonFiniteInput` when a
    /// scaled coefficient cannot be represented exactly.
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
        Ok(Equilibrated { problem, variables })
    }
}

fn exponent(value: f64) -> i32 {
    ((value.to_bits() >> 52) & 0x7ff) as i32 - 1023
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
