use std::sync::mpsc::{self, Sender};
use std::thread;

use anyhow::{Result, anyhow};

use crate::options::CliArgs;
use crate::output::{Event, OutputTarget};
use crate::runner::{self, CancelToken, Outcome};
use crate::system::Environment;
use crate::tui::data_structures::{AppEvent, CheckRequest, CheckScope};

/// Lists the steps on a worker thread and, if the request asks for it, dry-runs them all,
/// reporting both to the screen.
pub fn start_check(request: CheckRequest, env: Environment, tx: Sender<AppEvent>) {
    thread::spawn(move || {
        let CheckRequest { id, args, scope } = request;
        let listing = cli_args(args.clone())
            .and_then(|args| runner::listing(args, &env))
            .map_err(|err| format!("{err:#}"));
        let listed = listing.is_ok();
        let _ = tx.send(AppEvent::Listed {
            id,
            result: listing,
        });
        if !listed || scope == CheckScope::ListOnly {
            return;
        }
        let dry_run = [args, vec!["--dry-run".into(), "--no-log".into()]].concat();
        let result = forward_events(
            &tx,
            |event| AppEvent::Check { id, event },
            |target| runner::execute(cli_args(dry_run)?, &env, target, &CancelToken::new()),
        );
        let _ = tx.send(AppEvent::Checked { id, result });
    });
}

/// Runs devsetup with `args` on a worker thread, reporting every line to the screen.
/// `cancel` stops it before its next step.
pub fn start_run(args: Vec<String>, cancel: CancelToken, env: Environment, tx: Sender<AppEvent>) {
    thread::spawn(move || {
        let result = forward_events(&tx, AppEvent::Run, |target| {
            runner::execute(cli_args(args)?, &env, target, &cancel)
        });
        let _ = tx.send(AppEvent::RunDone(result));
    });
}

/// `args` as devsetup's own command line would parse them.
fn cli_args(args: Vec<String>) -> Result<CliArgs> {
    CliArgs::parse(args)?.ok_or_else(|| anyhow!("unexpected --help"))
}

/// Runs `work` with a channel for its output and passes every event on to the screen. Returns
/// after the last event was passed on, so the result never overtakes the output before it.
fn forward_events(
    tx: &Sender<AppEvent>,
    wrap: impl Fn(Event) -> AppEvent + Send,
    work: impl FnOnce(OutputTarget) -> Result<Outcome>,
) -> Result<Outcome, String> {
    let (events, received) = mpsc::channel();
    thread::scope(|scope| {
        // Ends once the run is over, because its output owns the only sender.
        scope.spawn(move || {
            for event in received {
                let _ = tx.send(wrap(event));
            }
        });
        work(OutputTarget::Channel(events)).map_err(|err| format!("{err:#}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{LineKind, Output};

    #[test]
    fn the_result_follows_the_last_event() {
        let (tx, rx) = mpsc::channel();
        let result = forward_events(&tx, AppEvent::Run, |target| {
            let output = Output::new(target);
            for number in 0..100 {
                output.publish(Event::Line {
                    kind: LineKind::Info,
                    text: number.to_string(),
                });
            }
            Ok(Outcome::new(0, None))
        });
        let _ = tx.send(AppEvent::RunDone(result));
        drop(tx);

        let received: Vec<AppEvent> = rx.into_iter().collect();
        assert_eq!(received.len(), 101);
        assert!(matches!(received.last(), Some(AppEvent::RunDone(Ok(_)))));
    }
}
