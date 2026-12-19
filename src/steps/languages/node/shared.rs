use anyhow::Result;

use crate::context::Context;
use crate::output::Status;
use crate::steps::languages::node::target::NodeTarget;
use crate::system::Version;

/// How the version manager's default Node relates to the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveNode {
    Missing,
    Target,
    Other,
}

impl ActiveNode {
    #[must_use]
    fn new(active: Option<&Version>, target: &NodeTarget) -> Self {
        match active {
            None => Self::Missing,
            Some(active) if target.is(active) => Self::Target,
            Some(_) => Self::Other,
        }
    }
}

/// What is left to do after `settle_node`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeWork {
    Settled,
    Switch,
}

/// Handles every case in which Node stays as it is: it is current, updates are off, or this is
/// a dry run, which says that it `would_run` a command.
pub fn settle_node(
    ctx: &mut Context,
    active: Option<&Version>,
    target: &NodeTarget,
    would_run: &str,
) -> NodeWork {
    let shown = active.map_or("", Version::as_str);
    let state = ActiveNode::new(active, target);
    let dry_status = match state {
        ActiveNode::Target => {
            report_node(ctx, active, target);
            return NodeWork::Settled;
        }
        ActiveNode::Other if ctx.args.skips_updates() => {
            ctx.out.skip("Node switch suppressed by --skip-updates.");
            ctx.out
                .record("Node", Status::Skipped, shown, &format!("target {target}"));
            return NodeWork::Settled;
        }
        ActiveNode::Other => Status::WouldUpdate,
        ActiveNode::Missing => Status::WouldInstall,
    };
    if !ctx.dry_run() {
        return NodeWork::Switch;
    }
    ctx.out.act(&format!("would run: {would_run}"));
    ctx.out
        .record("Node", dry_status, shown, &format!("-> {target}"));
    NodeWork::Settled
}

pub fn report_node(ctx: &mut Context, before: Option<&Version>, now: &NodeTarget) {
    let shown = now.to_string();
    match before {
        Some(before) if now.is(before) => {
            ctx.out.ok(&format!("Node {now} is installed and active."));
            ctx.out.record("Node", Status::UpToDate, &shown, "");
        }
        Some(before) => {
            ctx.out.ok(&format!("Node switched: {before} -> {now}"));
            ctx.out
                .record("Node", Status::Updated, &shown, &format!("was {before}"));
        }
        None => {
            ctx.out.ok(&format!("Node {now} installed and active."));
            ctx.out.record("Node", Status::Installed, &shown, "");
        }
    }
}

/// Official Node builds link libatomic, which minimal Debian/Ubuntu systems lack.
pub fn node_prerequisites(ctx: &mut Context) -> Result<()> {
    ctx.ensure_prerequisites("Node", &["libatomic1"], &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_active_node_is_compared_with_the_target() {
        let active: Version = "22.14.0".parse().unwrap();
        let newer = NodeTarget::Release("24.1.0".parse().unwrap());
        assert_eq!(ActiveNode::new(None, &newer), ActiveNode::Missing);
        assert_eq!(ActiveNode::new(Some(&active), &newer), ActiveNode::Other);
        assert_eq!(
            ActiveNode::new(Some(&active), &NodeTarget::Release(active.clone())),
            ActiveNode::Target
        );
    }
}
