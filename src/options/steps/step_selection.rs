use std::fmt;

use crate::options::steps::step_list::StepList;
use crate::step::Step;

/// Which steps the options ask for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum StepSelection {
    #[default]
    All,
    /// `--only`
    Only(Vec<Step>),
    /// `--skip`
    Except(Vec<Step>),
}

impl StepSelection {
    /// Skipping nothing is the same as not skipping.
    pub fn new(only: Option<StepList>, skip: Option<StepList>) -> Result<Self, SelectionConflict> {
        let skip = skip.map(StepList::into_steps).unwrap_or_default();
        match (only, skip.is_empty()) {
            (Some(_), false) => Err(SelectionConflict),
            (Some(only), true) => Ok(Self::Only(only.into_steps())),
            (None, false) => Ok(Self::Except(skip)),
            (None, true) => Ok(Self::All),
        }
    }

    #[must_use]
    pub fn selects(&self, step: Step) -> bool {
        match self {
            Self::All => true,
            Self::Only(steps) => steps.contains(&step),
            Self::Except(steps) => !steps.contains(&step),
        }
    }

    /// Whether the step was switched off by name, which even holds for one that always runs.
    #[must_use]
    pub fn rules_out(&self, step: Step) -> bool {
        match self {
            Self::All | Self::Only(_) => false,
            Self::Except(steps) => steps.contains(&step),
        }
    }

    /// The steps that were named, which have to exist on this platform.
    #[must_use]
    pub fn named(&self) -> &[Step] {
        match self {
            Self::All => &[],
            Self::Only(steps) | Self::Except(steps) => steps,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionConflict;

impl fmt::Display for SelectionConflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("--only and --skip cannot be combined")
    }
}

impl std::error::Error for SelectionConflict {}
