use anyhow::{Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::steps::languages::node::corepack::corepack;
use crate::steps::languages::node::runner::Runner;
use crate::steps::languages::node::shared::{node_prerequisites, report_node};
use crate::steps::languages::node::target::resolve_target;
use crate::system;

pub fn run_mise(ctx: &mut Context) -> Result<()> {
    node_prerequisites(ctx)?;
    ctx.out.phase("A) Node is managed by mise");
    let active = ctx
        .programs
        .capture("mise", &["current", "node"])
        .and_then(|run| system::first_version(&run.stdout))
        .unwrap_or_default();
    ctx.out.info(&format!(
        "Global Node version: {}",
        if active.is_empty() { "none" } else { &active }
    ));

    let target = resolve_target(ctx).unwrap_or_else(|| ctx.args.node_version.clone());
    ctx.out.info(&format!("Target Node version: {target}"));
    if !active.is_empty() && system::same_version(&active, &target) {
        report_node(ctx, &active, &active);
    } else if !active.is_empty() && ctx.args.skip_updates {
        ctx.out.skip("Node switch suppressed by --skip-updates.");
        ctx.out.record(
            "Node",
            Status::Skipped,
            &active,
            &format!("target {target}"),
        );
    } else if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: mise use -g node@{target}"));
        let status = if active.is_empty() {
            Status::WouldInstall
        } else {
            Status::WouldUpdate
        };
        ctx.out
            .record("Node", status, &active, &format!("-> {target}"));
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
            .and_then(|run| system::first_version(&run.stdout))
            .unwrap_or(target);
        report_node(ctx, &active, &now);
    }

    corepack(ctx, &Runner::Mise, "")?;
    if !ctx.dry_run() {
        ctx.programs.capture("mise", &["reshim"]);
    }
    Ok(())
}
