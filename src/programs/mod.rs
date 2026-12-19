mod command_output;
// The folder is named after the type it is about.
#[allow(clippy::module_inception)]
mod programs;
mod registry;

pub use command_output::CommandOutput;
pub use programs::{
    busy_programs, capture, expand_windows_vars, find_program, is_elevated_windows, is_root,
    refresh_path, run_attached, run_attached_with_env, run_logged, set_extra_env, tool_version,
};
pub use registry::{RegistryScope, broadcast_environment_change, registry_value};
