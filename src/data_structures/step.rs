use anyhow::Result;

use crate::context::Context;
use crate::options::CliArgs;
use crate::system::Platform;

/// One tool (or tool group) that the run detects, installs, updates and configures.
///
/// `run` records its own outcomes through `ctx.out.record`; an `Err` it returns is
/// recorded as a failure of the whole step by the runner, and the run continues.
pub trait Step {
    /// Short lowercase id for `--only` / `--skip`.
    fn id(&self) -> &'static str;

    /// Heading shown when the step starts.
    fn label(&self, ctx: &Context) -> String;

    /// Whether the step exists on this platform at all.
    fn supports(&self, platform: &Platform) -> bool;

    /// Whether the options ask for this step; opt-in steps override this.
    fn wanted(&self, _args: &CliArgs) -> bool {
        true
    }

    /// Whether the step can follow release candidates / previews (`--prerelease`) here.
    fn offers_prerelease(&self, _platform: &Platform) -> bool {
        false
    }

    /// Steps that keep shared state consistent run even when `--only` names others.
    fn always_runs(&self) -> bool {
        false
    }

    fn run(&self, ctx: &mut Context) -> Result<()>;
}
