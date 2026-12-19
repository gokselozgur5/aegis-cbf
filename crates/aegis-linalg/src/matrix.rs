#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat<const R: usize, const C: usize> {
    pub data: [[f64; C]; R],
}

pub type ColVec<const N: usize> = Mat<N, 1>;
