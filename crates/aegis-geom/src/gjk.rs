use crate::support::SupportError;
use crate::witness::MinkowskiSupport;
use crate::{reduce_simplex, ClosestFeature, Simplex, SimplexError};
use aegis_linalg::{ColVec, Mat};

/// Reason a query ended without an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GjkStop {
    /// The caller's iteration bound was reached.
    IterationLimit,
    /// A support point repeated before the distance converged.
    DuplicateSupport,
}

/// Result of a bounded separating-distance query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GjkOutcome {
    /// The shapes are apart, with one closest point on each.
    Separated {
        distance: f64,
        left: ColVec<3>,
        right: ColVec<3>,
    },
    /// The separation is zero within 1e-9. Overlapping shapes also end here
    /// because penetration depth is not computed. On curved shapes the
    /// witnesses of a grazing contact are accurate to about 1e-5.
    Touching { left: ColVec<3>, right: ColVec<3> },
    /// No distance is available.
    Unresolved(GjkStop),
}

/// Invalid input or arithmetic failure during a query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GjkError {
    /// A support mapping failed.
    Support(SupportError),
    /// The simplex reduction failed.
    Simplex(SimplexError),
}

/// Live simplex vertices with the source points that produced them.
#[allow(dead_code)]
struct Vertices {
    items: [MinkowskiSupport; 4],
    count: usize,
}

#[allow(dead_code)]
impl Vertices {
    fn push(&mut self, vertex: MinkowskiSupport) {
        self.items[self.count] = vertex;
        self.count += 1;
    }

    fn reduce(&self) -> Result<ClosestFeature, GjkError> {
        reduce_simplex(&Simplex {
            points: self.items.map(|item| item.difference),
            count: self.count,
        })
        .map_err(GjkError::Simplex)
    }

    /// Drops zero-weight vertices and returns both weighted witness points.
    fn retain(&mut self, weights: &[f64; 4]) -> (ColVec<3>, ColVec<3>) {
        let mut left = Mat { data: [[0.0]; 3] };
        let mut right = Mat { data: [[0.0]; 3] };
        let mut kept = 0;
        for (index, &weight) in weights.iter().enumerate().take(self.count) {
            if weight > 0.0 {
                let item = self.items[index];
                for axis in 0..3 {
                    left.data[axis][0] += weight * item.left.point.data[axis][0];
                    right.data[axis][0] += weight * item.right.point.data[axis][0];
                }
                self.items[kept] = item;
                kept += 1;
            }
        }
        self.count = kept;
        (left, right)
    }
}
