use std::time::SystemTime;

use devsetup::{Step, StepReport};

use crate::tracking::announced::Announced;
use crate::tracking::tool_status::{Standing, ToolStatus};

/// The tools as the last check and the runs since then left them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownTools {
    /// `None` before the first check on this machine.
    checked_at: Option<SystemTime>,
    tools: Vec<ToolStatus>,
    announced: Announced,
}

impl KnownTools {
    #[must_use]
    pub fn new(
        checked_at: Option<SystemTime>,
        tools: Vec<ToolStatus>,
        announced: Announced,
    ) -> Self {
        Self {
            checked_at,
            tools,
            announced,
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
    pub fn announced(&self) -> &Announced {
        &self.announced
    }

    /// The tools of `steps` that have an update.
    #[must_use]
    pub fn updates(&self, steps: &[Step]) -> Vec<ToolStatus> {
        self.tools
            .iter()
            .filter(|status| status.standing() == Standing::Outdated)
            .filter(|status| steps.contains(&status.step()))
            .cloned()
            .collect()
    }

    /// Takes over what a check found. Returns the updates of `steps` that are news.
    #[must_use]
    pub fn checked<'a>(
        &mut self,
        at: SystemTime,
        reports: impl IntoIterator<Item = &'a StepReport>,
        steps: &[Step],
    ) -> Vec<ToolStatus> {
        self.checked_at = Some(at);
        self.tools = statuses(reports);
        self.announced.forget_current(&self.tools);
        let updates = self.updates(steps);
        self.announced.announce(&updates)
    }

    /// Replaces what a run changed. Tools it didn't reach stay as they were, and so do those it
    /// failed on, because their update is still open.
    pub fn ran<'a>(&mut self, reports: impl IntoIterator<Item = &'a StepReport>) {
        let results: Vec<ToolStatus> = statuses(reports)
            .into_iter()
            .filter(|result| result.standing() != Standing::Unclear)
            .collect();
        for known in &mut self.tools {
            if let Some(result) = results.iter().find(|result| result.is_same_tool(known)) {
                *known = result.clone();
            }
        }
        let added: Vec<ToolStatus> = results
            .into_iter()
            .filter(|result| !self.tools.iter().any(|known| known.is_same_tool(result)))
            .collect();
        self.tools.extend(added);
        self.announced.forget_current(&self.tools);
    }
}

#[must_use]
fn statuses<'a>(reports: impl IntoIterator<Item = &'a StepReport>) -> Vec<ToolStatus> {
    reports
        .into_iter()
        .flat_map(|report| {
            report
                .records()
                .iter()
                .map(|record| ToolStatus::from_record(report.id(), record))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use devsetup::{Record, Status};

    use super::*;

    fn report(step: Step, tool: &str, status: Status, version: &str, detail: &str) -> StepReport {
        let mut report = StepReport::new(step, tool.into());
        report.add_record(Record::new(tool, status, version, detail));
        report
    }

    fn checked() -> (KnownTools, Vec<ToolStatus>) {
        let mut known = KnownTools::default();
        let reports = [
            report(Step::Git, "Git", Status::WouldUpdate, "1.0", "-> 1.1"),
            report(Step::Uv, "uv", Status::WouldUpdate, "2.0", "-> 2.1"),
            report(Step::Node, "Node", Status::UpToDate, "26.0.0", ""),
        ];
        let news = known.checked(SystemTime::UNIX_EPOCH, &reports, &[Step::Git, Step::Node]);
        (known, news)
    }

    #[test]
    fn only_updates_of_the_chosen_steps_are_news() {
        let (known, news) = checked();
        let names: Vec<&str> = news.iter().map(ToolStatus::tool).collect();
        assert_eq!(names, ["Git"]);
        assert_eq!(known.tools().len(), 3);
    }

    #[test]
    fn a_run_closes_the_updates_it_made() {
        let (mut known, _) = checked();
        known.ran(&[
            report(Step::Git, "Git", Status::Updated, "1.1", "was 1.0"),
            report(Step::Wsl, "WSL", Status::Installed, "2.6", ""),
            report(Step::Uv, "uv", Status::Failed, "", "no network"),
        ]);
        let open = known.updates(&[Step::Git, Step::Uv]);
        assert_eq!(
            open.iter().map(ToolStatus::tool).collect::<Vec<_>>(),
            ["uv"]
        );
        assert_eq!(known.tools().len(), 4);
        assert_eq!(known.tools()[0].installed(), "1.1");
    }
}
