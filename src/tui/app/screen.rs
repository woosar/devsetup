use crate::tui::app::summary::Summary;
use crate::tui::run::ActiveRun;

/// What is on the screen, with the state that only exists there.
#[derive(Debug, Default)]
pub enum Screen {
    #[default]
    Plan,
    /// The transcript of the selected step, from this line on.
    Detail {
        first_line: usize,
    },
    Run(ActiveRun),
    Summary(Summary),
}
