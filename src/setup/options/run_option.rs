use crate::setup::options::option_value::{OptionValue, Switch};
use crate::setup::options::text_kind::TextKind;

/// One option of the command line, as an interface offers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOption {
    label: &'static str,
    /// How it is spelled on the command line.
    flag: &'static str,
    scope: OptionScope,
    value: OptionValue,
}

/// What an option has an effect on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionScope {
    /// Also on what a check finds.
    CheckAndRun,
    /// A check sets this one itself.
    RunOnly,
}

/// What came of changing an option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionChange {
    Changed(OptionScope),
    /// It takes text, which the user has to type; this is the current one.
    NeedsText(String),
}

impl RunOption {
    #[must_use]
    pub fn flag(label: &'static str, flag: &'static str, default: Switch) -> Self {
        Self::new(
            label,
            flag,
            OptionValue::Flag {
                default,
                now: default,
            },
        )
    }

    #[must_use]
    pub fn text(
        label: &'static str,
        flag: &'static str,
        kind: TextKind,
        default: &'static str,
    ) -> Self {
        let now = default.to_string();
        Self::new(label, flag, OptionValue::Text { kind, default, now })
    }

    /// Starts on the first choice if `saved` is none of them.
    #[must_use]
    pub fn choice(
        label: &'static str,
        flag: &'static str,
        choices: &'static [&'static str],
        saved: Option<&str>,
    ) -> Self {
        let start = choices
            .iter()
            .find(|choice| Some(**choice) == saved)
            .or(choices.first())
            .copied()
            .unwrap_or_default();
        Self::new(
            label,
            flag,
            OptionValue::Choice {
                choices,
                start,
                now: start,
            },
        )
    }

    fn new(label: &'static str, flag: &'static str, value: OptionValue) -> Self {
        Self {
            label,
            flag,
            scope: OptionScope::CheckAndRun,
            value,
        }
    }

    #[must_use]
    pub fn only_for_runs(self) -> Self {
        Self {
            scope: OptionScope::RunOnly,
            ..self
        }
    }

    #[must_use]
    pub fn label(&self) -> &'static str {
        self.label
    }

    /// How it is spelled on the command line, which also tells it from the other options.
    #[must_use]
    pub fn spelling(&self) -> &'static str {
        self.flag
    }

    #[must_use]
    pub fn scope(&self) -> OptionScope {
        self.scope
    }

    #[must_use]
    pub fn value(&self) -> &OptionValue {
        &self.value
    }

    #[must_use]
    pub fn is_on(&self) -> bool {
        match self.value {
            OptionValue::Flag { now, .. } => now == Switch::On,
            OptionValue::Text { .. } | OptionValue::Choice { .. } => false,
        }
    }

    /// Flips a flag or moves to the next choice, wrapping around.
    pub fn change(&mut self) -> OptionChange {
        match &mut self.value {
            OptionValue::Flag { now, .. } => *now = now.flipped(),
            OptionValue::Choice { choices, now, .. } => {
                let next = choices.iter().skip_while(|choice| *choice != now).nth(1);
                *now = next.or(choices.first()).copied().unwrap_or_default();
            }
            OptionValue::Text { now, .. } => return OptionChange::NeedsText(now.clone()),
        }
        OptionChange::Changed(self.scope)
    }

    /// Sets the text of an option that takes one. A wrong text changes nothing; the error says
    /// what is wrong with it.
    pub fn set_text(&mut self, text: &str) -> Result<(), String> {
        match &mut self.value {
            OptionValue::Text { kind, now, .. } => {
                kind.check(text)?;
                *now = text.into();
            }
            OptionValue::Flag { .. } | OptionValue::Choice { .. } => {}
        }
        Ok(())
    }

    /// Picks one of the choices of an option that has some; anything else changes nothing.
    pub fn choose(&mut self, choice: &str) {
        match &mut self.value {
            OptionValue::Choice { choices, now, .. } => {
                *now = choices
                    .iter()
                    .copied()
                    .find(|offered| *offered == choice)
                    .unwrap_or(*now);
            }
            OptionValue::Flag { .. } | OptionValue::Text { .. } => {}
        }
    }

    /// The command-line words for it; nothing while it has its default.
    #[must_use]
    pub fn args(&self) -> Vec<String> {
        match &self.value {
            OptionValue::Flag { default, now } if now != default => vec![self.flag.into()],
            OptionValue::Text { default, now, .. } if now != default && !now.is_empty() => {
                vec![self.flag.into(), now.clone()]
            }
            OptionValue::Choice { start, now, .. } if now != start => {
                vec![self.flag.into(), (*now).into()]
            }
            OptionValue::Flag { .. } | OptionValue::Text { .. } | OptionValue::Choice { .. } => {
                Vec::new()
            }
        }
    }
}
