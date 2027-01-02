use crate::output::Record;
use crate::setup::report::output_line::OutputLine;
use crate::setup::report::step_row::StepRow;
use crate::setup::tone::Tone;
use crate::step::Step;

/// Everything one step reported, in order.
#[derive(Debug, Clone)]
pub struct StepReport {
    id: Step,
    label: String,
    lines: Vec<OutputLine>,
    records: Vec<Record>,
}

impl StepReport {
    #[must_use]
    pub fn new(id: Step, label: String) -> Self {
        Self {
            id,
            label,
            lines: Vec::new(),
            records: Vec::new(),
        }
    }

    pub fn add_line(&mut self, line: OutputLine) {
        self.lines.push(line);
    }

    pub fn add_record(&mut self, record: Record) {
        self.records.push(record);
    }

    #[must_use]
    pub fn id(&self) -> Step {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub fn lines(&self) -> &[OutputLine] {
        &self.lines
    }

    #[must_use]
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    #[must_use]
    pub fn failed(&self) -> bool {
        self.failures().next().is_some() || self.records.iter().any(Record::failed)
    }

    /// The lines that say what went wrong.
    pub fn failures(&self) -> impl Iterator<Item = &OutputLine> {
        self.lines.iter().filter(|line| line.is_failure())
    }

    /// The lines that say what a dry run would do.
    pub fn actions(&self) -> impl Iterator<Item = &OutputLine> {
        self.lines.iter().filter(|line| line.is_action())
    }

    #[must_use]
    pub fn row(&self) -> StepRow {
        StepRow::from_records(&self.records, self.id.main_tool())
            .unwrap_or_else(|| self.row_from_lines())
    }

    fn row_from_lines(&self) -> StepRow {
        if self.failed() {
            StepRow::note("error", Tone::Fail)
        } else if self.actions().next().is_some() {
            StepRow::note("changes", Tone::Update)
        } else {
            StepRow::note("ok", Tone::Ok)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{LineKind, Status};

    fn report(records: &[Record]) -> StepReport {
        let mut report = StepReport::new(Step::Git, "Git (+ curl)".into());
        records
            .iter()
            .for_each(|record| report.add_record(record.clone()));
        report
    }

    #[test]
    fn records_sum_up_the_step() {
        let git = Record::new("Git", Status::UpToDate, "2.43.0", "");
        let curl = Record::new("curl", Status::UpToDate, "8.5.0", "");
        assert_eq!(report(&[git, curl]).row().action(), "up to date · 2 parts");

        let uv = Record::new("uv", Status::WouldUpdate, "0.11.32", "uv self update");
        let row = report(&[uv]).row();
        assert_eq!(row.action(), "update");
        assert_eq!(row.installed(), "0.11.32");
        assert_eq!(row.tone(), Tone::Update);
    }

    #[test]
    fn the_node_row_shows_node_and_not_its_version_manager() {
        let mut report = StepReport::new(Step::Node, "Node latest via nvm".into());
        let nvm = Record::new("nvm", Status::UpToDate, "1.2.2", "");
        report.add_record(nvm.clone());
        report.add_record(Record::new(
            "Node",
            Status::WouldUpdate,
            "24.1.0",
            "-> 26.15.1",
        ));
        assert_eq!(report.row().installed(), "24.1.0");
        assert_eq!(report.row().latest(), "26.15.1");

        let mut without_node = StepReport::new(Step::Node, "Node latest via nvm".into());
        without_node.add_record(nvm);
        without_node.add_record(Record::new("pnpm", Status::UpToDate, "12.1.0", ""));
        assert_eq!(without_node.row().installed(), "1.2.2");
    }

    #[test]
    fn without_records_the_lines_sum_it_up() {
        let mut report = report(&[]);
        assert_eq!(report.row().action(), "ok");
        report.add_line(OutputLine::new(LineKind::Act, "would run: x".into()));
        assert_eq!(report.row().action(), "changes");
        report.add_line(OutputLine::new(LineKind::Fail, "x failed".into()));
        assert_eq!(report.row().action(), "error");
        assert!(report.failed());
    }
}
