use crate::step::{Step, UnknownStep};

/// `--prerelease all`.
const ALL: &str = "all";

/// The steps that follow prereleases instead of stable releases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrereleaseSteps {
    /// Every step that offers them.
    All,
    Named(Vec<Step>),
}

impl PrereleaseSteps {
    /// Reads the ids of `--prerelease`; `all` among them means every step.
    pub fn from_ids(ids: &[String]) -> Result<Self, UnknownStep> {
        let named = ids
            .iter()
            .filter(|id| *id != ALL)
            .map(|id| id.parse())
            .collect::<Result<Vec<Step>, _>>()?;
        Ok(if ids.iter().any(|id| id == ALL) {
            Self::All
        } else {
            Self::Named(named)
        })
    }

    pub fn includes(&self, step: Step) -> bool {
        match self {
            Self::All => true,
            Self::Named(steps) => steps.contains(&step),
        }
    }

    /// The steps asked for by name, which have to offer prereleases.
    pub fn named(&self) -> &[Step] {
        match self {
            Self::All => &[],
            Self::Named(steps) => steps,
        }
    }
}

impl Default for PrereleaseSteps {
    fn default() -> Self {
        Self::Named(Vec::new())
    }
}
