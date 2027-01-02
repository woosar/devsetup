mod command_output;
// The folder is named after the type it is about.
#[allow(clippy::module_inception)]
mod programs;
mod registry;
mod shell;
mod windowless;

pub use command_output::CommandOutput;
pub use programs::Programs;
pub use registry::{RegistryScope, broadcast_environment_change, registry_value};
pub use shell::new_shell;
pub use windowless::keep_windowless;
