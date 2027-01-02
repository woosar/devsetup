use std::fmt;
use std::str::FromStr;

/// One tool (or tool group) that a run detects, installs, updates and configures.
///
/// This is only the step's identity, so that the options can use it. What a step does needs
/// a `Context` and is in `steps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Step {
    SystemUpgrade,
    Git,
    GitHubCli,
    BuildTools,
    Zsh,
    Clipboard,
    Uv,
    Rust,
    DotNet,
    Protobuf,
    Node,
    Tauri,
    Wsl,
    Podman,
    PodmanDesktop,
    Kube,
    Prompt,
    Theme,
    ShellEnv,
}

impl Step {
    /// Every step in run order. Order matters: git before anything that clones, the C/C++
    /// build tools before the toolchains that link through them, the prompt
    /// before the theme that colours it, the shell config last.
    pub const ALL: [Self; 19] = [
        Self::SystemUpgrade,
        Self::Git,
        Self::GitHubCli,
        Self::BuildTools,
        Self::Zsh,
        Self::Clipboard,
        Self::Uv,
        Self::Rust,
        Self::DotNet,
        Self::Protobuf,
        Self::Node,
        Self::Tauri,
        Self::Wsl,
        Self::Podman,
        Self::PodmanDesktop,
        Self::Kube,
        Self::Prompt,
        Self::Theme,
        Self::ShellEnv,
    ];

    /// Short lowercase id for `--only` / `--skip`.
    pub fn id(self) -> &'static str {
        match self {
            Self::SystemUpgrade => "system",
            Self::Git => "git",
            Self::GitHubCli => "gh",
            Self::BuildTools => "build",
            Self::Zsh => "zsh",
            Self::Clipboard => "clipboard",
            Self::Uv => "uv",
            Self::Rust => "rust",
            Self::DotNet => "dotnet",
            Self::Protobuf => "protobuf",
            Self::Node => "node",
            Self::Tauri => "tauri",
            Self::Wsl => "wsl",
            Self::Podman => "podman",
            Self::PodmanDesktop => "podman-desktop",
            Self::Kube => "kube",
            Self::Prompt => "prompt",
            Self::Theme => "theme",
            Self::ShellEnv => "shell-env",
        }
    }

    /// The tool whose record has the versions that sum the step up, by the name it is recorded
    /// with. `None` if that is the first one the step records.
    #[must_use]
    pub fn main_tool(self) -> Option<&'static str> {
        match self {
            // Its version manager comes first.
            Self::Node => Some("Node"),
            Self::SystemUpgrade
            | Self::Git
            | Self::GitHubCli
            | Self::BuildTools
            | Self::Zsh
            | Self::Clipboard
            | Self::Uv
            | Self::Rust
            | Self::DotNet
            | Self::Protobuf
            | Self::Tauri
            | Self::Wsl
            | Self::Podman
            | Self::PodmanDesktop
            | Self::Kube
            | Self::Prompt
            | Self::Theme
            | Self::ShellEnv => None,
        }
    }

    /// The ids of `steps` as messages and options list them, joined with `separator`.
    pub fn join_ids(steps: &[Self], separator: &str) -> String {
        let ids: Vec<&str> = steps.iter().map(|step| step.id()).collect();
        ids.join(separator)
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.id())
    }
}

impl FromStr for Step {
    type Err = UnknownStep;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|step| step.id() == id)
            .ok_or_else(|| UnknownStep(id.to_string()))
    }
}

/// No step has this id, on any platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownStep(String);

impl fmt::Display for UnknownStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown step '{}'; available: {}",
            self.0,
            Step::join_ids(&Step::ALL, ", ")
        )
    }
}

impl std::error::Error for UnknownStep {}

#[cfg(test)]
mod tests {
    use super::*;

    /// A variant that is missing in `ALL` or listed twice breaks this, because `ShellEnv` is
    /// the last one.
    #[test]
    fn all_lists_every_step_once_in_order() {
        let positions: Vec<usize> = Step::ALL.iter().map(|step| *step as usize).collect();
        let expected: Vec<usize> = (0..=Step::ShellEnv as usize).collect();
        assert_eq!(positions, expected);
    }

    #[test]
    fn every_id_parses_back_to_its_step() {
        for step in Step::ALL {
            assert_eq!(step.id().parse(), Ok(step));
        }
    }

    #[test]
    fn an_unknown_id_names_the_available_steps() {
        let message = "gti".parse::<Step>().unwrap_err().to_string();
        assert!(message.starts_with("unknown step 'gti'; available: system, git, gh, build,"));
        assert!(message.ends_with("theme, shell-env"));
    }
}
