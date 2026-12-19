use anyhow::Result;

use crate::context::Context;
use crate::data_structures::Step;
use crate::options::CliArgs;
use crate::output::Status;
use crate::system::Platform;

/// Opt-in full system upgrade (`--system-upgrade`). On Arch this is the only supported way
/// to update packages, since upgrading one package alone is a partial upgrade.
pub struct SystemUpgradeStep;

impl Step for SystemUpgradeStep {
    fn id(&self) -> &'static str {
        "system"
    }

    fn label(&self, ctx: &Context) -> String {
        format!("Full system upgrade ({})", ctx.packages.manager().name())
    }

    fn supports(&self, platform: &Platform) -> bool {
        platform.is_linux()
    }

    fn wanted(&self, args: &CliArgs) -> bool {
        args.system_upgrade
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        let manager = ctx.packages.manager();
        if ctx.dry_run() {
            ctx.out
                .act(&format!("would run a full {} upgrade", manager.name()));
            ctx.out
                .record("system", Status::WouldUpdate, "", manager.name());
            return Ok(());
        }
        ctx.packages.system_upgrade(&ctx.programs, &ctx.out)?;
        ctx.apt_refreshed = true;
        ctx.out.ok("system packages are up to date");
        ctx.out
            .record("system", Status::Updated, "", manager.name());
        Ok(())
    }
}
