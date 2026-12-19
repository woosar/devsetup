use anyhow::Result;

use crate::context::Context;
use crate::output::Status;

pub fn label(ctx: &Context) -> String {
    format!("Full system upgrade ({})", ctx.package_manager().name())
}

/// Opt-in full system upgrade (`--system-upgrade`). On Arch this is the only supported way
/// to update packages, since upgrading one package alone is a partial upgrade.
pub fn run(ctx: &mut Context) -> Result<()> {
    let manager = ctx.package_manager();
    if ctx.dry_run() {
        ctx.act(&format!("would run a full {} upgrade", manager.name()));
        ctx.record("system", Status::WouldUpdate, "", manager.name());
        return Ok(());
    }
    ctx.upgrade_system()?;
    ctx.ok("system packages are up to date");
    ctx.record("system", Status::Updated, "", manager.name());
    Ok(())
}
