//! Source identifiers for the rows packed by [`compose`].
//!
//! Entry `i` of the origin table describes packed row `i` for `i < active_rows`;
//! later entries are `None`. Fixed-axis equalities use no inequality row, so
//! they have no entry and their sources are not identified.

use core::slice::from_ref;

use crate::compose::{compose, ComposeError, EnvelopeRows, EnvelopeSet};

/// The caller's source identifier and the row index within that source.
pub type RowOrigin<I> = Option<(I, usize)>;

/// Composes the sources and records which one emitted each packed row.
///
/// `ids[k]` names `sources[k]`. Errors are those of [`compose`].
pub fn compose_with_origins<I: Copy, const N: usize, const M: usize, const S: usize>(
    ids: &[I; S],
    sources: &[EnvelopeRows<'_, N>; S],
) -> Result<(EnvelopeSet<N, M>, [RowOrigin<I>; M]), ComposeError> {
    let set = compose(sources)?;
    let mut origins = [None; M];
    let mut packed = 0;
    for (&id, source) in ids.iter().zip(sources) {
        // Composing one source alone yields its row count.
        let rows = compose::<N, M>(from_ref(source))?.active_rows;
        for (local_row, origin) in origins[packed..packed + rows].iter_mut().enumerate() {
            *origin = Some((id, local_row));
        }
        packed += rows;
    }
    Ok((set, origins))
}
