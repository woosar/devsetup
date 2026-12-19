// The folder is named after the tool it is about.
#[allow(clippy::module_inception)]
mod aspire;
mod cli;
mod nuget;
mod templates;

pub use aspire::aspire;
