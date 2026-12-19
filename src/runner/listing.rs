use anyhow::Result;

use crate::options::CliArgs;
use crate::output::OutputTarget;
use crate::runner::prepared::Prepared;
use crate::step::Step;
use crate::system::Environment;

/// One step as `--list` shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepInfo {
    id: Step,
    label: String,
    runs: bool,
    offers_prerelease: bool,
}

impl StepInfo {
    pub fn id(&self) -> Step {
        self.id
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// Runs with the options the listing was made with.
    pub fn runs(&self) -> bool {
        self.runs
    }

    /// Can follow prereleases with `--prerelease`.
    pub fn offers_prerelease(&self) -> bool {
        self.offers_prerelease
    }
}

/// The steps this platform has, in run order.
#[derive(Debug, Clone)]
pub struct Listing {
    platform: String,
    steps: Vec<StepInfo>,
}

impl Listing {
    pub fn platform(&self) -> &str {
        &self.platform
    }

    pub fn steps(&self) -> &[StepInfo] {
        &self.steps
    }
}

/// Every step this platform supports, marked with whether `args` select it.
pub fn listing(args: CliArgs, env: &Environment) -> Result<Listing> {
    let prepared = Prepared::new(args, env, OutputTarget::Console)?;
    let selected = prepared.selected();
    let ctx = prepared.context();
    let steps = prepared
        .steps()
        .iter()
        .map(|step| StepInfo {
            id: *step,
            label: step.label(ctx),
            runs: selected.contains(step),
            offers_prerelease: step.offers_prerelease(ctx.platform()),
        })
        .collect();
    Ok(Listing {
        platform: ctx.platform().describe(),
        steps,
    })
}
