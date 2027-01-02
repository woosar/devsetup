//! What crosses over to the window, as `app/src/lib/protocol.ts` spells it. These types are
//! the only ones with serde, next to the files in `storage`; the state and the library know
//! nothing about them.

mod app_settings_dto;
mod line_dto;
mod option_dto;
mod option_edit;
mod overview_dto;
mod record_dto;
mod results_dto;
mod run_dto;
mod run_scope_dto;
mod run_start;
mod run_step_dto;
mod step_dto;
mod step_group;
mod terminal_dto;
mod terminal_theme;
mod tone_dto;
mod update;
mod value_dto;
mod workspace_dto;

pub use app_settings_dto::{AppSettingsDto, AutostartDto};
pub use line_dto::LineDto;
pub use option_edit::OptionEdit;
pub use overview_dto::OverviewDto;
pub use run_scope_dto::RunScopeDto;
pub use run_start::RunStart;
pub use terminal_dto::{IfBusy, TerminalAnswer, TerminalDto, TerminalJobDto};
pub use terminal_theme::TerminalTheme;
pub use update::{Interrupted, Source, Update};
pub use workspace_dto::WorkspaceDto;
