/// Tells a terminal from the ones before it, so that the end of an old one is ignored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TerminalId(u32);

impl TerminalId {
    #[must_use]
    pub fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }

    #[must_use]
    pub fn number(self) -> u32 {
        self.0
    }
}
