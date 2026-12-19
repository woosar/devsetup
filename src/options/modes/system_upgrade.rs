/// Whether Linux upgrades all of its packages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SystemUpgrade {
    #[default]
    Skip,
    /// Before the other steps.
    First,
}
