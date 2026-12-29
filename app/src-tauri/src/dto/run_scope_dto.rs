use serde::Deserialize;

use crate::workspace::RunScope;

/// Which steps the user wants to run.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunScopeDto {
    Selected,
    Failed,
}

impl From<RunScopeDto> for RunScope {
    fn from(scope: RunScopeDto) -> Self {
        match scope {
            RunScopeDto::Selected => Self::Selected,
            RunScopeDto::Failed => Self::Failed,
        }
    }
}
