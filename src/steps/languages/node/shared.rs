use anyhow::Result;

use crate::context::Context;
use crate::output::Status;
use crate::steps::languages::node::target::NodeTarget;
use crate::system::Version;

pub fn report_node(ctx: &mut Context, before: Option<&Version>, now: &NodeTarget) {
    match before {
        Some(before) if now.is(before) => {
            ctx.out.ok(&format!("Node {now} is installed and active."));
            ctx.out
                .record("Node", Status::UpToDate, &now.to_string(), "");
        }
        Some(before) => {
            ctx.out.ok(&format!("Node switched: {before} -> {now}"));
            ctx.out.record(
                "Node",
                Status::Updated,
                &now.to_string(),
                &format!("was {before}"),
            );
        }
        None => {
            ctx.out.ok(&format!("Node {now} installed and active."));
            ctx.out
                .record("Node", Status::Installed, &now.to_string(), "");
        }
    }
}

/// Official Node builds link libatomic, which minimal Debian/Ubuntu systems lack.
pub fn node_prerequisites(ctx: &mut Context) -> Result<()> {
    ctx.ensure_prerequisites("Node", &["libatomic1"], &[])
}
