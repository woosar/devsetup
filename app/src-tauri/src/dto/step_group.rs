use devsetup::Step;
use serde::Serialize;

/// Under which heading the window lists a step, in the order of the headings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StepGroup {
    Base,
    Shell,
    Languages,
    Containers,
}

impl From<Step> for StepGroup {
    fn from(step: Step) -> Self {
        match step {
            Step::SystemUpgrade | Step::Git | Step::GitHubCli | Step::BuildTools => Self::Base,
            Step::Zsh | Step::Clipboard | Step::Prompt | Step::Theme | Step::ShellEnv => {
                Self::Shell
            }
            Step::Uv | Step::Rust | Step::DotNet | Step::Protobuf | Step::Node | Step::Tauri => {
                Self::Languages
            }
            Step::Wsl | Step::Podman | Step::PodmanDesktop | Step::Kube => Self::Containers,
        }
    }
}
