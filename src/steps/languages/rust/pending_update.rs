use crate::system::Version;

/// One thing a run has to do to bring an installed Rust up to date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingUpdate {
    /// Install the wanted toolchain and make it the default.
    SwitchToolchain,
    UpdateToolchains,
    UpdateRustup,
}

/// How the active toolchain relates to the wanted one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveToolchain {
    Missing,
    /// The other one of stable and beta.
    OtherTrain,
    /// The wanted one, or a deliberate choice such as a nightly.
    Keep,
}

impl ActiveToolchain {
    /// `default` is the name of rustup's default toolchain, `wanted` is `stable` or `beta`.
    #[must_use]
    pub fn new(rustc: Option<&Version>, default: &str, wanted: &str) -> Self {
        let is_ours = default.starts_with("stable") || default.starts_with("beta");
        if rustc.is_none() {
            Self::Missing
        } else if is_ours && !default.starts_with(wanted) {
            Self::OtherTrain
        } else {
            Self::Keep
        }
    }
}

impl PendingUpdate {
    /// Everything there is to do, in order. `check` is the output of `rustup check`; if it is
    /// empty, rustup has to find out by itself whether the toolchains are outdated.
    #[must_use]
    pub fn all(active: ActiveToolchain, check: &[String]) -> Vec<Self> {
        let outdated: Vec<&String> = check
            .iter()
            .filter(|line| line.to_lowercase().contains("update available"))
            .collect();
        let is_rustup = |line: &str| line.trim_start().starts_with("rustup ");
        let switch = match active {
            ActiveToolchain::Missing | ActiveToolchain::OtherTrain => Some(Self::SwitchToolchain),
            ActiveToolchain::Keep => None,
        };
        let toolchains = (check.is_empty() || outdated.iter().any(|line| !is_rustup(line)))
            .then_some(Self::UpdateToolchains);
        let rustup = outdated
            .iter()
            .any(|line| is_rustup(line))
            .then_some(Self::UpdateRustup);
        [switch, toolchains, rustup].into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURRENT: &str = "stable-x86_64-pc-windows-msvc - Up to date : 1.99.1";
    const OUTDATED: &str = "stable-x86_64-pc-windows-msvc - Update available : 1.98.0 -> 1.99.1";
    const RUSTUP_CURRENT: &str = "rustup - Up to date : 1.29.0";
    const RUSTUP_OUTDATED: &str = "rustup - Update available : 1.28.2 -> 1.29.0";

    fn pending(active: ActiveToolchain, check: &[&str]) -> Vec<PendingUpdate> {
        let check: Vec<String> = check.iter().map(ToString::to_string).collect();
        PendingUpdate::all(active, &check)
    }

    #[test]
    fn nothing_is_pending_when_everything_is_current() {
        assert_eq!(
            pending(ActiveToolchain::Keep, &[CURRENT, RUSTUP_CURRENT]),
            []
        );
    }

    #[test]
    fn toolchains_and_rustup_are_told_apart() {
        assert_eq!(
            pending(ActiveToolchain::Keep, &[OUTDATED, RUSTUP_CURRENT]),
            [PendingUpdate::UpdateToolchains]
        );
        assert_eq!(
            pending(ActiveToolchain::Keep, &[CURRENT, RUSTUP_OUTDATED]),
            [PendingUpdate::UpdateRustup]
        );
    }

    #[test]
    fn without_an_answer_the_toolchains_are_updated() {
        assert_eq!(
            pending(ActiveToolchain::Missing, &[]),
            [
                PendingUpdate::SwitchToolchain,
                PendingUpdate::UpdateToolchains
            ]
        );
    }

    #[test]
    fn only_stable_and_beta_are_switched() {
        let rustc: Version = "1.99.1".parse().unwrap();
        let active = |default| ActiveToolchain::new(Some(&rustc), default, "beta");
        assert_eq!(active("stable-x86_64"), ActiveToolchain::OtherTrain);
        assert_eq!(active("beta-x86_64"), ActiveToolchain::Keep);
        assert_eq!(active("nightly-x86_64"), ActiveToolchain::Keep);
        assert_eq!(
            ActiveToolchain::new(None, "stable-x86_64", "stable"),
            ActiveToolchain::Missing
        );
    }
}
