use anyhow::{Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::steps::languages::node::corepack::corepack;
use crate::steps::languages::node::runner::Runner;
use crate::steps::languages::node::shared::{node_prerequisites, report_node};
use crate::steps::languages::node::target::NodeTarget;
use crate::system::Version;

pub fn run_mise(ctx: &mut Context) -> Result<()> {
    node_prerequisites(ctx)?;
    ctx.out.phase("A) Node is managed by mise");
    let active = ctx
        .programs
        .capture("mise", &["current", "node"])
        .and_then(|run| Version::find_in(&run.stdout));
    ctx.out.info(&format!(
        "Global Node version: {}",
        active.as_ref().map_or("none", Version::as_str)
    ));

    let active_text = active.as_ref().map_or("", Version::as_str);
    let target = NodeTarget::resolve(ctx);
    ctx.out.info(&format!("Target Node version: {target}"));
    if active.as_ref().is_some_and(|active| target.is(active)) {
        report_node(ctx, active.as_ref(), &target);
    } else if active.is_some() && ctx.args.skip_updates {
        ctx.out.skip("Node switch suppressed by --skip-updates.");
        ctx.out.record(
            "Node",
            Status::Skipped,
            active_text,
            &format!("target {target}"),
        );
    } else if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: mise use -g node@{target}"));
        let status = if active.is_none() {
            Status::WouldInstall
        } else {
            Status::WouldUpdate
        };
        ctx.out
            .record("Node", status, active_text, &format!("-> {target}"));
    } else {
        let run =
            ctx.programs
                .run_logged(&ctx.out, "mise", &["use", "-g", &format!("node@{target}")])?;
        if !run.success() {
            bail!(
                "mise use -g node@{target} failed with exit code {}",
                run.code
            );
        }
        let now = ctx
            .programs
            .capture("mise", &["current", "node"])
            .and_then(|run| Version::find_in(&run.stdout))
            .map_or(target, NodeTarget::Release);
        report_node(ctx, active.as_ref(), &now);
    }

    corepack(ctx, &Runner::Mise, "")?;
    if !ctx.dry_run() {
        ctx.programs.capture("mise", &["reshim"]);
    }
    Ok(())
}
