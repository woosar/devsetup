use anyhow::Result;

use crate::options::CliArgs;
use crate::output::OutputTarget;
use crate::runner::prepared::{prepare, select};
use crate::step::Step;

/// One step as `--list` shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepInfo {
    pub id: Step,
    pub label: String,
    /// Runs with the options the listing was made with.
    pub runs: bool,
    /// Can follow prereleases with `--prerelease`.
    pub offers_prerelease: bool,
}

/// The steps this platform has, in run order.
#[derive(Debug, Clone)]
pub struct Listing {
    pub platform: String,
    pub steps: Vec<StepInfo>,
}

/// Every step this platform supports, marked with whether `args` select it.
pub fn listing(args: CliArgs) -> Result<Listing> {
    let prepared = prepare(args, OutputTarget::Console)?;
    let selected = select(&prepared.ctx.args, &prepared.steps);
    let steps = prepared
        .steps
        .iter()
        .map(|step| StepInfo {
            id: *step,
            label: step.label(&prepared.ctx),
            runs: selected.contains(step),
            offers_prerelease: step.offers_prerelease(&prepared.ctx.platform),
        })
        .collect();
    Ok(Listing {
        platform: prepared.ctx.platform.describe(),
        steps,
    })
}
