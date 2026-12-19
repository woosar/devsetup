use crate::output::{Event, LineKind, Record};
use crate::step::Step;
use crate::tui::data_structures::Tone;

/// One line a step printed, kept for the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputLine {
    pub kind: LineKind,
    pub text: String,
}

/// Everything one step reported, in order.
#[derive(Debug, Clone)]
pub struct StepReport {
    pub id: Step,
    pub label: String,
    pub lines: Vec<OutputLine>,
    pub records: Vec<Record>,
}

/// How the plan and run screens sum a step up in one row.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub installed: String,
    pub latest: String,
    pub action: String,
    pub tone: Tone,
}

impl StepReport {
    pub fn failed(&self) -> bool {
        self.lines.iter().any(|line| line.kind == LineKind::Fail)
            || self
                .records
                .iter()
                .any(|record| record.tone() == Tone::Fail)
    }

    pub fn actions(&self) -> impl Iterator<Item = &OutputLine> {
        self.lines.iter().filter(|line| line.kind == LineKind::Act)
    }

    pub fn outcome(&self) -> Outcome {
        match self.records.as_slice() {
            [] => self.outcome_from_lines(),
            [record] => single_outcome(record),
            records => combined_outcome(records),
        }
    }

    fn outcome_from_lines(&self) -> Outcome {
        let (action, tone) = match (self.failed(), self.actions().next().is_some()) {
            (true, _) => ("error", Tone::Fail),
            (false, true) => ("changes", Tone::Update),
            (false, false) => ("ok", Tone::Ok),
        };
        Outcome::note(action, tone)
    }
}

impl Outcome {
    pub fn note(action: &str, tone: Tone) -> Self {
        Self {
            installed: String::new(),
            latest: String::new(),
            action: action.into(),
            tone,
        }
    }
}

impl OutputLine {
    /// The marker shown in front of the text and its tone, as the console prints it.
    pub fn marker(&self) -> (&'static str, Tone) {
        match self.kind {
            LineKind::Ok => ("[ OK ] ", Tone::Ok),
            LineKind::Act => ("[ >> ] ", Tone::Update),
            LineKind::Warn => ("[WARN] ", Tone::Update),
            LineKind::Fail => ("[FAIL] ", Tone::Fail),
            LineKind::Skip => ("[SKIP] ", Tone::Dim),
            LineKind::Phase => ("> ", Tone::Dim),
            LineKind::Output => ("  │ ", Tone::Dim),
            LineKind::Info => ("", Tone::Plain),
        }
    }

    pub fn text_tone(&self) -> Tone {
        match self.kind {
            LineKind::Phase | LineKind::Output => Tone::Dim,
            LineKind::Warn => Tone::Update,
            _ => Tone::Plain,
        }
    }
}

/// Feeds one event into the report list: a step event opens a report, lines and records
/// belong to the latest one.
pub fn absorb(reports: &mut Vec<StepReport>, event: Event) {
    match event {
        Event::Step { id, label, .. } => reports.push(StepReport {
            id,
            label,
            lines: Vec::new(),
            records: Vec::new(),
        }),
        Event::Line { kind, text } => push_to_last(reports, |report| {
            report.lines.push(OutputLine { kind, text })
        }),
        Event::Record(record) => push_to_last(reports, |report| report.records.push(record)),
    }
}

fn push_to_last(reports: &mut [StepReport], add: impl FnOnce(&mut StepReport)) {
    if let Some(report) = reports.last_mut() {
        add(report);
    }
}

fn single_outcome(record: &Record) -> Outcome {
    let note = record.note();
    let action = if note.is_empty() || record.status.changes() {
        record.status.action().to_string()
    } else {
        format!("{} · {note}", record.status.action())
    };
    Outcome {
        installed: record.version.clone(),
        latest: record.latest().into(),
        action,
        tone: record.tone(),
    }
}

fn combined_outcome(records: &[Record]) -> Outcome {
    let changes = records
        .iter()
        .filter(|record| record.status.changes())
        .count();
    let failures = records
        .iter()
        .filter(|record| record.tone() == Tone::Fail)
        .count();
    let counts: Vec<String> = [(changes, "to change"), (failures, "failed")]
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, label)| format!("{count} {label}"))
        .collect();
    let state = if counts.is_empty() {
        "up to date".to_string()
    } else {
        counts.join(" · ")
    };
    let first = &records[0];
    Outcome {
        installed: first.version.clone(),
        latest: first.latest().into(),
        action: format!("{state} · {} parts", records.len()),
        tone: records
            .iter()
            .map(Record::tone)
            .fold(Tone::Dim, Tone::worst),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::Status;

    fn events() -> Vec<Event> {
        let record = |tool: &str, status, version: &str, detail: &str| {
            Event::Record(Record {
                tool: tool.into(),
                status,
                version: version.into(),
                detail: detail.into(),
            })
        };
        vec![
            Event::Line {
                kind: LineKind::Info,
                text: "before any step".into(),
            },
            Event::Step {
                id: Step::Git,
                label: "Git (+ curl)".into(),
                total: 2,
            },
            Event::Line {
                kind: LineKind::Ok,
                text: "Git 2.43.0 found".into(),
            },
            record("Git", Status::UpToDate, "2.43.0", ""),
            record("curl", Status::UpToDate, "8.5.0", ""),
            Event::Step {
                id: Step::Uv,
                label: "uv".into(),
                total: 2,
            },
            Event::Line {
                kind: LineKind::Act,
                text: "would run: uv self update".into(),
            },
            record("uv", Status::WouldUpdate, "0.11.32", "uv self update"),
        ]
    }

    #[test]
    fn splits_events_into_steps() {
        let mut reports = Vec::new();
        events()
            .into_iter()
            .for_each(|event| absorb(&mut reports, event));
        assert_eq!(reports.len(), 2);
        assert_eq!(reports[0].id, Step::Git);
        assert_eq!(reports[0].records.len(), 2);
        assert_eq!(reports[0].lines.len(), 1);
        assert_eq!(reports[1].actions().count(), 1);
    }

    #[test]
    fn sums_up_steps() {
        let mut reports = Vec::new();
        events()
            .into_iter()
            .for_each(|event| absorb(&mut reports, event));
        assert_eq!(reports[0].outcome().action, "up to date · 2 parts");
        let uv = reports[1].outcome();
        assert_eq!(uv.action, "update");
        assert_eq!(uv.installed, "0.11.32");
        assert_eq!(uv.tone, Tone::Update);
    }
}
