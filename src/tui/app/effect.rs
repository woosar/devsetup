use crate::runner::CancelToken;
use crate::tui::app::check_request::CheckRequest;
use crate::tui::app::run_request::RunRequest;

/// What the event loop should do for the screen, which can't do it itself.
#[derive(Debug, Clone)]
pub enum Effect {
    Check(CheckRequest),
    Run {
        args: Vec<String>,
        cancel: CancelToken,
    },
    /// Ask for the sudo password, then start the run.
    ConfirmSudo(RunRequest),
    /// Run these arguments with the plain output, outside the screen.
    RunPlain(Vec<String>),
    OpenShell,
    /// Restart Windows and come back after the sign-in.
    Restart,
    Quit,
}
