mod completions;
// The folder is named after the step it is about.
#[allow(clippy::module_inception)]
mod kube;
mod kube_tool;
mod kubeconfig;
mod tools;

pub use kube::{label, run};
