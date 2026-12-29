use crate::output::{Event, Record};
use crate::setup::report::output_line::OutputLine;
use crate::setup::report::step_report::StepReport;
use crate::step::Step;

/// The reports of one check or run, in the order the steps ran.
#[derive(Debug, Clone, Default)]
pub struct StepReports(Vec<StepReport>);

impl StepReports {
    /// A step event opens a report; lines and records belong to the latest one.
    pub fn absorb(&mut self, event: Event) {
        match event {
            Event::Step { id, label, .. } => self.0.push(StepReport::new(id, label)),
            Event::Line { kind, text } => {
                if let Some(report) = self.0.last_mut() {
                    report.add_line(OutputLine::new(kind, text));
                }
            }
            Event::Record(record) => {
                if let Some(report) = self.0.last_mut() {
                    report.add_record(record);
                }
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &StepReport> {
        self.0.iter()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn get(&self, index: usize) -> Option<&StepReport> {
        self.0.get(index)
    }

    /// The step that reported last.
    #[must_use]
    pub fn last(&self) -> Option<&StepReport> {
        self.0.last()
    }

    #[must_use]
    pub fn of(&self, step: Step) -> Option<&StepReport> {
        self.iter().find(|report| report.id() == step)
    }

    /// Every record together with the step it belongs to.
    pub fn records(&self) -> impl Iterator<Item = (&StepReport, &Record)> {
        self.iter()
            .flat_map(|report| report.records().iter().map(move |record| (report, record)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{LineKind, Status};

    #[test]
    fn splits_events_into_steps() {
        let mut reports = StepReports::default();
        for event in [
            Event::Line {
                kind: LineKind::Info,
                text: "before any step".into(),
            },
            Event::Step {
                id: Step::Git,
                label: "Git".into(),
                total: 2,
            },
            Event::Record(Record::new("Git", Status::UpToDate, "2.51.0", "")),
            Event::Step {
                id: Step::Uv,
                label: "uv".into(),
                total: 2,
            },
            Event::Line {
                kind: LineKind::Act,
                text: "would run: uv self update".into(),
            },
        ] {
            reports.absorb(event);
        }
        let ids: Vec<Step> = reports.iter().map(StepReport::id).collect();
        assert_eq!(ids, [Step::Git, Step::Uv]);
        assert!(reports.of(Step::Git).unwrap().lines().is_empty());
        assert_eq!(reports.records().count(), 1);
        assert_eq!(reports.last().unwrap().lines().len(), 1);
    }
}
