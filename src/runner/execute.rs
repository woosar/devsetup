use anyhow::{Result, bail};

use crate::context::Context;
use crate::options::{CliArgs, LogTarget};
use crate::output::{OutputTarget, Status};
use crate::runner::prepared::Prepared;
use crate::runner::refused::Refused;
use crate::runner::{CancelToken, Outcome};
use crate::step::Step;
use crate::system::Environment;

/// Runs the selected steps, writes the run log and the summary. Output goes to
/// `target`. Once `cancel` is triggered, no further step starts.
pub fn execute(
    args: CliArgs,
    env: &Environment,
    target: OutputTarget,
    cancel: &CancelToken,
) -> Result<Outcome> {
    let prepared = Prepared::new(args, env, target)?;
    let selected = prepared.selected();
    let mut ctx = prepared.into_context();
    if ctx.platform.is_windows() && ctx.programs.find("winget").is_none() {
        bail!(Refused::new(
            "winget (App Installer) was not found on PATH.\nInstall 'App Installer' from the Microsoft Store or https://github.com/microsoft/winget-cli/releases/latest"
        ));
    }
    let code = run_steps(&mut ctx, &selected, cancel);
    let log = ctx.out.log_file();
    Ok(Outcome::new(code, log))
}

fn run_steps(ctx: &mut Context, selected: &[Step], cancel: &CancelToken) -> i32 {
    let mode = if ctx.dry_run() {
        "dry run"
    } else if ctx.args.skips_updates() {
        "install-only run"
    } else {
        "normal run"
    };
    let log_dir = match ctx.args.log() {
        LogTarget::Off => None,
        LogTarget::DefaultDir => Some(ctx.platform.home().join("dev_install_logs")),
        LogTarget::Dir(dir) => Some(dir.clone()),
    };
    if let Some(dir) = log_dir {
        let platform = ctx.platform.describe();
        ctx.out.start_log(dir, mode, &platform);
    }

    ctx.out
        .banner(&format!("devsetup — {}", ctx.platform.describe()));
    if ctx.dry_run() {
        ctx.out
            .info("MODE: dry run - nothing will be installed or changed.");
    }
    if ctx.args.skips_updates() {
        ctx.out
            .info("MODE: install-only - existing tools will not be updated.");
    }

    run_each(ctx, selected, cancel, Step::run);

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

/// Runs the steps in order with `run_step`, until one of them cancels the run.
fn run_each(
    ctx: &mut Context,
    selected: &[Step],
    cancel: &CancelToken,
    run_step: impl Fn(Step, &mut Context) -> Result<()>,
) {
    let total = selected.len();
    for (index, step) in selected.iter().copied().enumerate() {
        if cancel.is_cancelled() {
            ctx.out.warn("cancelled; the remaining steps were not run");
            break;
        }
        let label = step.label(ctx);
        ctx.out.step(step, index + 1, total, &label);
        if let Err(err) = run_step(step, ctx) {
            ctx.out.fail(&format!("{err:#}"));
            ctx.out
                .record(step.id(), Status::Failed, "", &format!("{err:#}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};

    use super::*;
    use crate::output::{Event, Output, Reporter};
    use crate::programs::Programs;
    use crate::system::Platform;

    #[test]
    fn a_cancelled_run_stops_before_the_next_step() {
        let args = CliArgs::parse(vec!["--dry-run".into(), "--no-log".into()])
            .unwrap()
            .unwrap();
        let (events, received) = mpsc::channel();
        let output = Arc::new(Output::new(OutputTarget::Channel(events)));
        let env = Environment::read();
        let programs = Programs::new(Arc::clone(&output), env.clone());
        let platform = Platform::detect(&env).unwrap();
        let mut ctx = Context::new(
            args,
            env.clone(),
            platform,
            Reporter::new(output, &env),
            programs,
        );

        let cancel = CancelToken::new();
        // Cancels its own run, as the c key does while a step works.
        run_each(&mut ctx, &[Step::Git, Step::Uv], &cancel, |_, ctx| {
            cancel.cancel();
            ctx.out.ok("still finishes");
            Ok(())
        });
        drop(ctx);

        let seen: Vec<Event> = received.into_iter().collect();
        let steps = seen
            .iter()
            .filter(|event| matches!(event, Event::Step { .. }))
            .count();
        let said = |wanted: &str| {
            seen.iter()
                .any(|event| matches!(event, Event::Line { text, .. } if text == wanted))
        };
        assert_eq!(steps, 1);
        assert!(said("still finishes"));
        assert!(said("cancelled; the remaining steps were not run"));
    }
}
