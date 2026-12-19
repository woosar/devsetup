use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, bail};

use crate::context::Context;
use crate::data_structures::Step;
use crate::options::CliArgs;
use crate::output::{Status, end_log};
use crate::programs::find_program;
use crate::runner::Outcome;
use crate::runner::prepared::{Prepared, prepare, select};
use crate::runner::refused::Refused;

/// Set by a screen's cancel; the run stops before its next step.
static CANCELLED: AtomicBool = AtomicBool::new(false);

pub fn cancel() {
    CANCELLED.store(true, Ordering::SeqCst);
}

/// Runs the selected steps, writes the run log and the summary. Output goes to the console,
/// or to the event sink while one is set.
pub fn execute(args: CliArgs) -> Result<Outcome> {
    let Prepared { mut ctx, steps } = prepare(args)?;
    if ctx.platform.is_windows() && find_program("winget").is_none() {
        bail!(Refused(
            "winget (App Installer) was not found on PATH.\nInstall 'App Installer' from the Microsoft Store or https://github.com/microsoft/winget-cli/releases/latest".into()
        ));
    }
    CANCELLED.store(false, Ordering::SeqCst);
    let selected = select(&ctx.args, &steps);
    let code = run_steps(&mut ctx, &selected);
    let log = ctx.out.log_file();
    end_log();
    Ok(Outcome { code, log })
}

fn run_steps(ctx: &mut Context, selected: &[&dyn Step]) -> i32 {
    let mode = if ctx.dry_run() {
        "dry run"
    } else if ctx.args.skip_updates {
        "install-only run"
    } else {
        "normal run"
    };
    if !ctx.args.no_log {
        let dir = ctx
            .args
            .log_dir
            .clone()
            .unwrap_or_else(|| ctx.platform.home.join("dev_install_logs"));
        let platform = ctx.platform.describe();
        ctx.out.start_log(dir, mode, &platform);
    }

    ctx.out
        .banner(&format!("devsetup — {}", ctx.platform.describe()));
    if ctx.dry_run() {
        ctx.out
            .info("MODE: dry run - nothing will be installed or changed.");
    }
    if ctx.args.skip_updates {
        ctx.out
            .info("MODE: install-only - existing tools will not be updated.");
    }

    let total = selected.len();
    for (index, step) in selected.iter().enumerate() {
        if CANCELLED.load(Ordering::SeqCst) {
            ctx.out.warn("cancelled; the remaining steps were not run");
            break;
        }
        let label = step.label(ctx);
        ctx.out.step(step.id(), index + 1, total, &label);
        if let Err(err) = step.run(ctx) {
            ctx.out.fail(&format!("{err:#}"));
            ctx.out
                .record(step.id(), Status::Failed, "", &format!("{err:#}"));
        }
    }

    let (changed, failed) = ctx.out.finish();
    ctx.out.plain("");
    if ctx.dry_run() {
        ctx.out
            .plain("  Dry run - nothing was installed or changed.");
    }
    if changed > 0 && !ctx.dry_run() {
        ctx.out.plain(
            "  Some tools changed. Open a new terminal so PATH and shell config pick them up.",
        );
    }
    if failed > 0 {
        ctx.out.plain(&format!("  {failed} step(s) failed."));
        return 1;
    }
    ctx.out.plain("  All steps completed.");
    0
}
