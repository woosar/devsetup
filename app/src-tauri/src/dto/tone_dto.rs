use devsetup::Tone;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToneDto {
    Plain,
    Ok,
    Changed,
    Update,
    Install,
    Fail,
    Dim,
    Running,
}

impl From<Tone> for ToneDto {
    fn from(tone: Tone) -> Self {
        match tone {
            Tone::Plain => Self::Plain,
            Tone::Ok => Self::Ok,
            Tone::Changed => Self::Changed,
            Tone::Update => Self::Update,
            Tone::Install => Self::Install,
            Tone::Fail => Self::Fail,
            Tone::Dim => Self::Dim,
            Tone::Running => Self::Running,
        }
    }
}
