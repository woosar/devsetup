/// Moves a cursor within `0..len`, clamped at both ends.
#[must_use]
pub fn moved(cursor: usize, delta: isize, len: usize) -> usize {
    cursor
        .saturating_add_signed(delta)
        .min(len.saturating_sub(1))
}
