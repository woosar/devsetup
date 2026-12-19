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

    /// Six steps for tests: the first one doesn't run, and Rust and .NET offer prereleases.
    #[cfg(test)]
    pub fn sample() -> Self {
        let step = |id, label: &str| StepInfo {
            id,
            label: label.into(),
            runs: id != Step::SystemUpgrade,
            offers_prerelease: matches!(id, Step::Rust | Step::DotNet),
        };
        Self {
            platform: "Test OS, x86_64".into(),
            steps: vec![
                step(Step::SystemUpgrade, "Full system upgrade"),
                step(Step::Git, "Git"),
                step(Step::Rust, "Rust (rustup, stable toolchain)"),
                step(Step::DotNet, ".NET SDK latest (stable) + Aspire tooling"),
                step(Step::Node, "Node latest via nvm (+ corepack, pnpm)"),
                step(Step::Wsl, "WSL"),
            ],
        }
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
