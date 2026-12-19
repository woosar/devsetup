use anyhow::Result;

use crate::context::Context;
use crate::output::Status;

pub fn label(ctx: &Context) -> String {
    format!("Full system upgrade ({})", ctx.packages.manager().name())
}

/// Opt-in full system upgrade (`--system-upgrade`). On Arch this is the only supported way
/// to update packages, since upgrading one package alone is a partial upgrade.
pub fn run(ctx: &mut Context) -> Result<()> {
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
