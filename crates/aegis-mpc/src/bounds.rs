use aegis_linalg::{ColVec, Mat};

use crate::CondenseError;

/// Inclusive componentwise limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxBounds<const D: usize> {
    pub lower: ColVec<D>,
    pub upper: ColVec<D>,
}

/// Reduced inequalities `a * u <= b` in the first `active_rows` rows.
#[derive(Clone, Debug, PartialEq)]
pub struct CondensedBounds<const M: usize, const N: usize> {
    pub a: Mat<M, N>,
    pub b: ColVec<M>,
    pub active_rows: usize,
}

impl<const D: usize> BoxBounds<D> {
    /// Converts bounds on an affine value to bounds on its linear part.
    pub fn shifted(&self, offset: &ColVec<D>) -> Result<Self, CondenseError> {
        let mut result = *self;
        for (([lower], [upper]), [offset]) in result
            .lower
            .data
            .iter_mut()
            .zip(&mut result.upper.data)
            .zip(&offset.data)
        {
            if !lower.is_finite() || !upper.is_finite() {
                return Err(CondenseError::NonFinite);
            }
            if *lower > *upper {
                return Err(CondenseError::InvertedBounds);
            }
            *lower -= offset;
            *upper -= offset;
            if !lower.is_finite() || !upper.is_finite() {
                return Err(CondenseError::NonFinite);
            }
        }
        Ok(result)
    }
}

impl<const M: usize, const N: usize> CondensedBounds<M, N> {
    /// Appends upper and lower rows for each axis of an affine value.
    pub fn append<const D: usize>(
        &mut self,
        map: &crate::AffineState<D, N>,
        bounds: &BoxBounds<D>,
    ) -> Result<(), CondenseError> {
        D.checked_mul(2)
            .and_then(|rows| self.active_rows.checked_add(rows))
            .filter(|&end| end <= M)
            .ok_or(CondenseError::CapacityExceeded)?;
        if map.gain.data.iter().flatten().any(|v| !v.is_finite()) {
            return Err(CondenseError::NonFinite);
        }
        let shifted = bounds.shifted(&map.offset)?;
        for ((row, [upper]), [lower]) in map
            .gain
            .data
            .iter()
            .zip(shifted.upper.data)
            .zip(shifted.lower.data)
        {
            let i = self.active_rows;
            self.a.data[i] = *row;
            self.a.data[i + 1] = row.map(|value| -value);
            self.b.data[i] = [upper];
            self.b.data[i + 1] = [-lower];
            self.active_rows += 2;
        }
        Ok(())
    }
}

impl<const NX: usize, const NU: usize, const H: usize, const N: usize>
    crate::PredictionMap<NX, NU, H, N>
{
    /// Builds upper and lower rows for each state axis, then each input axis,
    /// at each step in time order. Unused rows are zero.
    pub fn condense_bounds<const M: usize>(
        &self,
        states: &[BoxBounds<NX>],
        inputs: &[BoxBounds<NU>],
    ) -> Result<CondensedBounds<M, N>, CondenseError> {
        if states.len() != self.horizon || inputs.len() != self.horizon {
            return Err(CondenseError::StageCountMismatch);
        }
        NX.checked_add(NU)
            .and_then(|axes| axes.checked_mul(self.horizon))
            .and_then(|axes| axes.checked_mul(2))
            .filter(|&rows| rows <= M)
            .ok_or(CondenseError::CapacityExceeded)?;
        let mut result = CondensedBounds {
            a: Mat {
                data: [[0.0; N]; M],
            },
            b: ColVec { data: [[0.0]; M] },
            active_rows: 0,
        };
        for (step, ((state, bounds), input_bounds)) in
            self.states().iter().zip(states).zip(inputs).enumerate()
        {
            result.append(state, bounds)?;
            result.append(&self.input_map(step), input_bounds)?;
        }
        Ok(result)
    }
}
