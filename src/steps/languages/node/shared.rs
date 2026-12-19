use anyhow::Result;

use crate::context::Context;
use crate::output::Status;

pub fn report_node(ctx: &mut Context, before: &str, now: &str) {
    if before == now {
        ctx.out.ok(&format!("Node {now} is installed and active."));
        ctx.out.record("Node", Status::UpToDate, now, "");
    } else if before.is_empty() {
        ctx.out.ok(&format!("Node {now} installed and active."));
        ctx.out.record("Node", Status::Installed, now, "");
    } else {
        ctx.out.ok(&format!("Node switched: {before} -> {now}"));
        ctx.out
            .record("Node", Status::Updated, now, &format!("was {before}"));
    }
}

/// Official Node builds link libatomic, which minimal Debian/Ubuntu systems lack.
pub fn node_prerequisites(ctx: &mut Context) -> Result<()> {
    ctx.ensure_prerequisites("Node", &["libatomic1"], &[])
}
