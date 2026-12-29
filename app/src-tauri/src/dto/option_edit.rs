use devsetup::{OptionChange, RunOption};
use serde::Deserialize;

/// How the user changes an option.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OptionEdit {
    /// Flips a flag.
    Flip,
    /// Replaces a text.
    Text { text: String },
    /// Picks one of the choices.
    Choose { choice: String },
}

impl OptionEdit {
    /// The error says what is wrong with the text.
    pub fn apply(&self, option: &mut RunOption) -> Result<(), String> {
        match self {
            Self::Flip => match option.change() {
                OptionChange::Changed(_) => Ok(()),
                OptionChange::NeedsText(_) => Err(format!("{} takes a text", option.spelling())),
            },
            Self::Text { text } => option.set_text(text.trim()),
            Self::Choose { choice } => {
                option.choose(choice);
                Ok(())
            }
        }
    }
}
