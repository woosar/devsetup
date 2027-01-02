use std::time::SystemTime;

use devsetup::Step;

use crate::tracking::known_tools::KnownTools;
use crate::tracking::tool_status::{Standing, ToolStatus};

/// What the tray shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overview {
    checked_at: Option<SystemTime>,
    /// Those with an update first, otherwise in the order of the steps.
    tools: Vec<ToolStatus>,
    /// Those that Update would update.
    updates: Vec<ToolStatus>,
    activity: Activity,
}

/// What the app is busy with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Activity {
    #[default]
    Idle,
    Checking,
    Running,
}

impl Overview {
    /// `selected` are the steps that the plan would run.
    #[must_use]
    pub fn new(known: &KnownTools, selected: &[Step], activity: Activity) -> Self {
        let (outdated, others): (Vec<ToolStatus>, Vec<ToolStatus>) = known
            .tools()
            .iter()
            .cloned()
            .partition(|status| status.standing() == Standing::Outdated);
        Self {
            checked_at: known.checked_at(),
            tools: [outdated, others].concat(),
            updates: known.updates(selected),
            activity,
        }
    }

    #[must_use]
    pub fn checked_at(&self) -> Option<SystemTime> {
        self.checked_at
    }

    #[must_use]
    pub fn tools(&self) -> &[ToolStatus] {
        &self.tools
    }

    #[must_use]
    pub fn updates(&self) -> &[ToolStatus] {
        &self.updates
    }

    #[must_use]
    pub fn activity(&self) -> Activity {
        self.activity
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracking::announced::Announced;

    fn status(step: Step, standing: Standing) -> ToolStatus {
        ToolStatus::new(step, step.to_string(), "1".into(), String::new(), standing)
    }

    #[test]
    fn updates_come_first_and_only_selected_ones_are_open() {
        let known = KnownTools::new(
            None,
            vec![
                status(Step::Git, Standing::Current),
                status(Step::Uv, Standing::Outdated),
                status(Step::Rust, Standing::Missing),
                status(Step::Node, Standing::Outdated),
            ],
            Announced::default(),
        );
        let overview = Overview::new(&known, &[Step::Git, Step::Node], Activity::Idle);
        let steps = |tools: &[ToolStatus]| tools.iter().map(ToolStatus::step).collect::<Vec<_>>();
        assert_eq!(
            steps(overview.tools()),
            [Step::Uv, Step::Node, Step::Git, Step::Rust]
        );
        assert_eq!(steps(overview.updates()), [Step::Node]);
    }
}
