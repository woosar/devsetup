use std::str::FromStr;

use crate::options::steps::step_list::ids;
use crate::options::steps::track::Track;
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
    #[must_use]
    pub fn track(&self, step: Step) -> Track {
        match self {
            Self::All => Track::Prerelease,
            Self::Named(steps) if steps.contains(&step) => Track::Prerelease,
            Self::Named(_) => Track::Stable,
        }
    }

    /// The steps asked for by name, which have to offer prereleases.
    #[must_use]
    pub fn named(&self) -> &[Step] {
        match self {
            Self::All => &[],
            Self::Named(steps) => steps,
        }
    }
}

/// Reads the ids of `--prerelease`; `all` among them means every step.
impl FromStr for PrereleaseSteps {
    type Err = UnknownStep;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let ids = ids(text);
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
}

impl Default for PrereleaseSteps {
    fn default() -> Self {
        Self::Named(Vec::new())
    }
}
