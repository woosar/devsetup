use std::fmt;
use std::str::FromStr;

use crate::step::{Step, UnknownStep};

/// Step ids separated by commas, as `--only` and `--skip` take them. Spaces and capitals don't
/// matter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StepList(Vec<Step>);

impl StepList {
    /// For `--only`: a list without a step is more likely an empty variable in a script than a
    /// wish to run nothing, or everything.
    pub fn at_least_one(text: &str) -> Result<Self, InvalidStepList> {
        let list: Self = text.parse().map_err(InvalidStepList::Unknown)?;
        if list.0.is_empty() {
            return Err(InvalidStepList::Empty);
        }
        Ok(list)
    }

    #[must_use]
    pub fn into_steps(self) -> Vec<Step> {
        self.0
    }
}

impl FromStr for StepList {
    type Err = UnknownStep;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        ids(text)
            .iter()
            .map(|id| id.parse())
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

/// The ids in a list, in lower case.
#[must_use]
pub fn ids(text: &str) -> Vec<String> {
    text.split(',')
        .map(|id| id.trim().to_lowercase())
        .filter(|id| !id.is_empty())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidStepList {
    Empty,
    Unknown(UnknownStep),
}

impl fmt::Display for InvalidStepList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("name at least one step (see --list)"),
            Self::Unknown(unknown) => unknown.fmt(f),
        }
    }
}

impl std::error::Error for InvalidStepList {}
