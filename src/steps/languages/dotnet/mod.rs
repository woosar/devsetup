mod aspire;
mod channel;
// The folder is named after the step it is about.
#[allow(clippy::module_inception)]
mod dotnet;
mod sdk;
mod sdk_linux;
mod sdk_windows;

pub use dotnet::{label, run};
