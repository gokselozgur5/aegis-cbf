use crate::{problem::is_finite, QpProblem};
use aegis_linalg::{AegisError, ColVec, Mat};

#[derive(Clone, Copy)]
struct Constraint<'a, const N: usize> {
    row: &'a [f64; N],
    bound: f64,
    scale: f64,
}

impl<const N: usize> Constraint<'_, N> {
    fn value(&self, point: &ColVec<N>) -> f64 {
        self.row
            .iter()
            .zip(&point.data)
            .map(|(&a, &[x])| a * x)
            .sum()
    }

    fn correct_pair(&self, other: Self, point: &ColVec<N>, value: f64) -> Option<ColVec<N>> {
        let a = self.normal();
        let b = other.normal();
        let dot =
            |u: &[f64; N], v: &[f64; N]| -> f64 { u.iter().zip(v).map(|(&x, &y)| x * y).sum() };
        let cross = dot(&a, &b);
        if cross >= 0.0 {
            return None;
        }
        // Equalize the inward slopes without dividing by a Gram determinant.
        let weight = (dot(&a, &a) - cross) / (dot(&b, &b) - cross);
        let direction = core::array::from_fn(|i| a[i] + weight * b[i]);
        let slope = dot(&a, &direction).min(dot(&b, &direction));
        if slope <= 0.0 {
            return None;
        }
        let gap = (value - self.bound) / self.scale;
        let other_gap = (other.value(point) - other.bound) / other.scale;
        let magnitude: f64 = point.data.iter().map(|[x]| x.abs() * f64::EPSILON).sum();
        let margin = (4.0 * N as f64 * magnitude).next_up();
        let step = (gap.max(other_gap) + margin) / slope;
        let candidate = Mat {
            data: core::array::from_fn(|i| [point.data[i][0] - step * direction[i]]),
        };
        (is_finite(&candidate)
            && self.value(&candidate) < self.bound
            && other.value(&candidate) < other.bound)
            .then_some(candidate)
    }

    fn normal(&self) -> [f64; N] {
        self.row.map(|a| a / self.scale)
    }
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Searches from the origin using at most `max_iterations` projection steps.
    ///
    /// Every nonconstant populated inequality must hold strictly. Satisfied
    /// constant inequalities are redundant. A zero budget checks the origin.
    ///
    /// Before projecting, the search checks for negative constant bounds and
    /// contradictory pairs with exactly proportional, opposing normals. This check
    /// examines at most a quadratic number of pairs in the populated row count.
    /// A feasible problem can still exhaust the projection budget. Arithmetic
    /// that produces a nonfinite value returns `AegisError::NonFiniteInput`.
    pub fn feasible_start(&self, max_iterations: usize) -> Result<ColVec<N>, AegisError> {
        self.validate()?;
        self.check_infeasibility()?;
        let mut point = Mat { data: [[0.0]; N] };
        let mut remaining = max_iterations;
        let mut history: [Option<Constraint<'_, N>>; 2] = [None; 2];
        loop {
            let mut violation = None;
            let rows = self.a.data.iter().zip(&self.b.data);
            for (row, &[bound]) in rows.take(self.active_rows) {
                let scale = row.iter().fold(0.0_f64, |max, a| max.max(a.abs()));
                if scale == 0.0 {
                    continue;
                }
                let constraint = Constraint { row, bound, scale };
                let value = constraint.value(&point);
                if !value.is_finite() {
                    return Err(AegisError::NonFiniteInput);
                }
                if value >= bound && violation.is_none() {
                    violation = Some((constraint, value));
                }
            }
            let Some((constraint, value)) = violation else {
                return Ok(point);
            };
            if remaining == 0 {
                return Err(AegisError::IterationLimitReached);
            }
            remaining -= 1;
            if let [Some(earlier), Some(previous)] = history {
                if core::ptr::eq(earlier.row, constraint.row) {
                    if let Some(candidate) = constraint.correct_pair(previous, &point, value) {
                        point = candidate;
                        history = [None; 2];
                        continue;
                    }
                }
            }
            history = [history[1], Some(constraint)];
            let Constraint { row, bound, scale } = constraint;
            let normal = constraint.normal();
            let norm_squared: f64 = normal.iter().map(|a| a * a).sum();
            let mut step = ((bound.next_down() - value) / scale) / norm_squared;
            if step == 0.0 {
                // A strict target can disappear when divided by the squared norm.
                // Keep a nonzero step along the largest component of the normal.
                step = 0.0_f64.next_down();
            }
            let mut moved = false;
            for ([x], a) in point.data.iter_mut().zip(normal) {
                let previous = *x;
                *x += step * a;
                moved |= *x != previous;
            }
            if !step.is_finite() || !is_finite(&point) {
                return Err(AegisError::NonFiniteInput);
            }
            if !moved {
                // Rounding erased the projection. Move every available
                // coordinate opposite its coefficient in the original row.
                for ([x], &a) in point.data.iter_mut().zip(row) {
                    let next = if a > 0.0 {
                        x.next_down()
                    } else if a < 0.0 {
                        x.next_up()
                    } else {
                        continue;
                    };
                    if next.is_finite() {
                        *x = next;
                    }
                }
            }
        }
    }

    fn check_infeasibility(&self) -> Result<(), AegisError> {
        let rows = self.a.data.iter().zip(&self.b.data).take(self.active_rows);
        for (index, (row, &[bound])) in rows.clone().enumerate() {
            if bound < 0.0 && row.iter().all(|&a| a == 0.0) {
                return Err(AegisError::PrimalInfeasible);
            }
            let Some((pivot, lead)) = row.iter().enumerate().find(|(_, &a)| a != 0.0) else {
                continue;
            };
            for (other, &[other_bound]) in rows.clone().take(index) {
                let other_lead = other.get(pivot).copied().unwrap_or(0.0);
                let (left, right) = (lead.abs(), other_lead.abs());
                // Positive weights cancel the normals. Their weighted bounds
                // must sum to a strictly negative value to prove infeasibility.
                if right != 0.0
                    && lead.is_sign_negative() != other_lead.is_sign_negative()
                    && product_key(bound, right) < product_key(-other_bound, left)
                    && row
                        .iter()
                        .zip(other)
                        .all(|(&a, &b)| product_key(a, right) == product_key(-b, left))
                {
                    return Err(AegisError::PrimalInfeasible);
                }
            }
        }
        Ok(())
    }
}

// Order finite binary64 products exactly, including products outside the
// binary64 exponent range. Both signed zeros have the same key.
fn product_key(a: f64, b: f64) -> (i8, i32, u128) {
    fn parts(value: f64) -> (u128, i32) {
        let bits = value.to_bits();
        let exponent = ((bits >> 52) & 0x7ff) as i32;
        let fraction = u128::from(bits & ((1 << 52) - 1));
        if exponent == 0 {
            (fraction, -1074)
        } else {
            (fraction | (1 << 52), exponent - 1075)
        }
    }

    let (a_significand, a_exponent) = parts(a);
    let (b_significand, b_exponent) = parts(b);
    let significand = a_significand * b_significand;
    if significand == 0 {
        return (0, 0, 0);
    }
    // Align the leading bit so the exponent orders unequal magnitudes first.
    let shift = significand.leading_zeros();
    let exponent = a_exponent + b_exponent - shift as i32;
    let significand = significand << shift;
    if a.is_sign_negative() == b.is_sign_negative() {
        (1, exponent, significand)
    } else {
        (-1, -exponent, !significand)
    }
}
