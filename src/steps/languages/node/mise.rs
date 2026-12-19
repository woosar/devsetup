use anyhow::{Result, bail};

use crate::context::Context;
use crate::programs::Programs;
use crate::steps::languages::node::corepack::corepack;
use crate::steps::languages::node::runner::Runner;
use crate::steps::languages::node::shared::{
    NodeWork, node_prerequisites, report_node, settle_node,
};
use crate::steps::languages::node::target::NodeTarget;
use crate::system::Version;

pub fn run_mise(ctx: &mut Context) -> Result<()> {
    node_prerequisites(ctx)?;
    ctx.out.phase("A) Node is managed by mise");
    let active = global_node(&ctx.programs);
    ctx.out.info(&format!(
        "Global Node version: {}",
        active.as_ref().map_or("none", Version::as_str)
    ));

    let target = NodeTarget::resolve(ctx);
    ctx.out.info(&format!("Target Node version: {target}"));
    let command = format!("mise use -g node@{target}");
    match settle_node(ctx, active.as_ref(), &target, &command) {
        NodeWork::Settled => {}
        NodeWork::Switch => switch_node(ctx, active.as_ref(), target)?,
    }

    corepack(ctx, &Runner::Mise, "")?;
    if !ctx.dry_run() {
        ctx.programs.capture("mise", &["reshim"]);
    }
    Ok(())
}

fn switch_node(ctx: &mut Context, active: Option<&Version>, target: NodeTarget) -> Result<()> {
    let run =
        ctx.programs
            .run_logged(&ctx.out, "mise", &["use", "-g", &format!("node@{target}")])?;
    if !run.success() {
        bail!(
            "mise use -g node@{target} failed with exit code {}",
            run.code()
        );
    }
    let now = global_node(&ctx.programs).map_or(target, NodeTarget::Release);
    report_node(ctx, active, &now);
    Ok(())
}

fn global_node(programs: &Programs) -> Option<Version> {
    programs
        .capture("mise", &["current", "node"])
        .and_then(|run| Version::find_in(run.stdout()))
}
