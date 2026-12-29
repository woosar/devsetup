use std::fmt;

use devsetup::{OutputLine, StepReport, StepReports};
use tauri::ipc::Channel;

use crate::dto::{LineDto, Source, Update, WorkspaceDto};
use crate::workspace::{Phase, Workspace};

/// The way to the window, as soon as there is one that listens.
#[derive(Default)]
pub struct Updates {
    window: Option<Channel<Update>>,
}

/// By hand, because a channel has none.
impl fmt::Debug for Updates {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Updates")
            .field("is_connected", &self.is_connected())
            .finish()
    }
}

impl Updates {
    /// Tells `window` everything there is to show, and what changes from now on.
    pub fn connect(&mut self, window: Channel<Update>, workspace: &Workspace) {
        self.window = Some(window);
        self.send(Update::LinesCleared {
            source: Source::Check,
        });
        for step in workspace.plan().steps() {
            if let Some(report) = workspace.plan().report(step) {
                self.send_lines(Source::Check, report);
            }
        }
        self.send(Update::LinesCleared {
            source: Source::Run,
        });
        for report in run_reports(workspace)
            .into_iter()
            .flat_map(StepReports::iter)
        {
            self.send_lines(Source::Run, report);
        }
        self.send_workspace(workspace);
    }

    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.window.is_some()
    }

    /// The window may be gone already; the work goes on without it.
    pub fn send(&self, update: Update) {
        if let Some(window) = &self.window {
            let _ = window.send(update);
        }
    }

    pub fn send_workspace(&self, workspace: &Workspace) {
        self.send(Update::Workspace {
            workspace: Box::new(WorkspaceDto::from(workspace)),
        });
    }

    fn send_lines(&self, source: Source, report: &StepReport) {
        self.send(Update::Lines {
            source,
            step: report.id().id(),
            lines: lines(report.lines()),
        });
    }
}

#[must_use]
pub fn lines(lines: &[OutputLine]) -> Vec<LineDto> {
    lines.iter().map(LineDto::from).collect()
}

fn run_reports(workspace: &Workspace) -> Option<&StepReports> {
    match workspace.phase() {
        Phase::Planning => None,
        Phase::Running { run, .. } => Some(run.reports()),
        Phase::Finished(results) => Some(results.run().reports()),
    }
}
