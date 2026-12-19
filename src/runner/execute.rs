use anyhow::{Result, bail};

use crate::context::Context;
use crate::data_structures::Step;
use crate::options::CliArgs;
use crate::output::{OutputTarget, Status};
use crate::runner::prepared::{Prepared, prepare, select};
use crate::runner::refused::Refused;
use crate::runner::{CancelToken, Outcome};

/// Runs the selected steps, writes the run log and the summary. Output goes to
/// `target`. Once `cancel` is triggered, no further step starts.
pub fn execute(args: CliArgs, target: OutputTarget, cancel: &CancelToken) -> Result<Outcome> {
    let Prepared { mut ctx, steps } = prepare(args, target)?;
    if ctx.platform.is_windows() && ctx.programs.find("winget").is_none() {
        bail!(Refused(
            "winget (App Installer) was not found on PATH.\nInstall 'App Installer' from the Microsoft Store or https://github.com/microsoft/winget-cli/releases/latest".into()
        ));
    }
    let selected = select(&ctx.args, &steps);
    let code = run_steps(&mut ctx, &selected, cancel);
    let log = ctx.out.log_file();
    Ok(Outcome { code, log })
}

fn run_steps(ctx: &mut Context, selected: &[&dyn Step], cancel: &CancelToken) -> i32 {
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
        if cancel.is_cancelled() {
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

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};

    use super::*;
    use crate::output::{Event, Output, Reporter};
    use crate::programs::Programs;
    use crate::system::Platform;

    /// Cancels its own run, as the c key does while a step works.
    struct CancellingStep(CancelToken);

    impl Step for CancellingStep {
        fn id(&self) -> &'static str {
            "cancelling"
        }

        fn label(&self, _ctx: &Context) -> String {
            "Cancelling".into()
        }

        fn supports(&self, _platform: &Platform) -> bool {
            true
        }

        fn run(&self, ctx: &mut Context) -> Result<()> {
            self.0.cancel();
            ctx.out.ok("still finishes");
            Ok(())
        }
    }

    #[test]
    fn a_cancelled_run_stops_before_the_next_step() {
        let args = CliArgs::parse(vec!["--dry-run".into(), "--no-log".into()])
            .unwrap()
            .unwrap();
        let (events, received) = mpsc::channel();
        let output = Arc::new(Output::new(OutputTarget::Channel(events)));
        let programs = Programs::new(Arc::clone(&output));
        let platform = Platform::detect().unwrap();
        let mut ctx = Context::new(args, platform, Reporter::new(output), programs);

        let cancel = CancelToken::new();
        let step = CancellingStep(cancel.clone());
        run_steps(&mut ctx, &[&step, &step], &cancel);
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
