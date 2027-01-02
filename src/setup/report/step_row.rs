use crate::output::Record;
use crate::setup::tone::Tone;

/// How the plan and run screens sum a step up in one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepRow {
    installed: String,
    latest: String,
    action: String,
    tone: Tone,
}

impl StepRow {
    /// A row about a step without any results.
    #[must_use]
    pub fn note(action: &str, tone: Tone) -> Self {
        Self {
            installed: String::new(),
            latest: String::new(),
            action: action.into(),
            tone,
        }
    }

    /// The versions are those of `main_tool`, or of the first record without one. `None` if
    /// there are no records.
    #[must_use]
    pub fn from_records(records: &[Record], main_tool: Option<&str>) -> Option<Self> {
        match records {
            [] => None,
            [record] => Some(Self::single(record)),
            [first, ..] => {
                let main = records
                    .iter()
                    .find(|record| Some(record.tool()) == main_tool)
                    .unwrap_or(first);
                Some(Self::combined(main, records))
            }
        }
    }

    fn single(record: &Record) -> Self {
        let action = record.status().action();
        let note = record.note();
        Self {
            installed: record.version().into(),
            latest: record.latest().into(),
            action: if note.is_empty() || record.status().changes() {
                action.to_string()
            } else {
                format!("{action} · {note}")
            },
            tone: record.tone(),
        }
    }

    /// Versions are those of `main`, one of the records.
    fn combined(main: &Record, records: &[Record]) -> Self {
        let changes = records
            .iter()
            .filter(|record| record.status().changes())
            .count();
        let failures = records.iter().filter(|record| record.failed()).count();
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
        Self {
            installed: main.version().into(),
            latest: main.latest().into(),
            action: format!("{state} · {} parts", records.len()),
            tone: records
                .iter()
                .map(Record::tone)
                .fold(Tone::Dim, Tone::worst),
        }
    }

    /// The same versions, but nothing is going to happen to the step.
    #[must_use]
    pub fn set_aside(self, action: &str) -> Self {
        Self {
            action: action.into(),
            tone: Tone::Dim,
            ..self
        }
    }

    #[must_use]
    pub fn installed(&self) -> &str {
        &self.installed
    }

    #[must_use]
    pub fn latest(&self) -> &str {
        &self.latest
    }

    #[must_use]
    pub fn action(&self) -> &str {
        &self.action
    }

    #[must_use]
    pub fn tone(&self) -> Tone {
        self.tone
    }
}
