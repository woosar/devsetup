use anyhow::Result;

use crate::context::Context;
use crate::options::CliArgs;
use crate::step::Step;
use crate::steps::base::{build_tools, git, github_cli, system_upgrade};
use crate::steps::containers::{kube, podman, podman_desktop, wsl};
use crate::steps::languages::{dotnet, node, protobuf, rust, tauri, uv};
use crate::steps::shell::{clipboard, prompt, shell_env, theme, zsh};
use crate::system::Platform;

/// What the steps do. This is apart from the enum, because it needs `Context`, which is above
/// the options, and the options need the enum.
impl Step {
    /// Heading shown when the step starts.
    pub fn label(self, ctx: &Context) -> String {
        match self {
            Self::SystemUpgrade => system_upgrade::label(ctx),
            Self::Git => git::label(ctx),
            Self::GitHubCli => github_cli::label(ctx),
            Self::BuildTools => build_tools::label(ctx),
            Self::Zsh => zsh::label(ctx),
            Self::Clipboard => clipboard::label(ctx),
            Self::Uv => uv::label(ctx),
            Self::Rust => rust::label(ctx),
            Self::DotNet => dotnet::label(ctx),
            Self::Protobuf => protobuf::label(ctx),
            Self::Node => node::label(ctx),
            Self::Tauri => tauri::label(ctx),
            Self::Wsl => wsl::label(ctx),
            Self::Podman => podman::label(ctx),
            Self::PodmanDesktop => podman_desktop::label(ctx),
            Self::Kube => kube::label(ctx),
            Self::Prompt => prompt::label(ctx),
            Self::Theme => theme::label(ctx),
            Self::ShellEnv => shell_env::label(ctx),
        }
    }

    /// Does the step's work and records its outcomes through `ctx.record`. The runner
    /// records an `Err` as a failure of the whole step, and the run continues.
    pub fn run(self, ctx: &mut Context) -> Result<()> {
        match self {
            Self::SystemUpgrade => system_upgrade::run(ctx),
            Self::Git => git::run(ctx),
            Self::GitHubCli => github_cli::run(ctx),
            Self::BuildTools => build_tools::run(ctx),
            Self::Zsh => zsh::run(ctx),
            Self::Clipboard => clipboard::run(ctx),
            Self::Uv => uv::run(ctx),
            Self::Rust => rust::run(ctx),
            Self::DotNet => dotnet::run(ctx),
            Self::Protobuf => protobuf::run(ctx),
            Self::Node => node::run(ctx),
            Self::Tauri => tauri::run(ctx),
            Self::Wsl => wsl::run(ctx),
            Self::Podman => podman::run(ctx),
            Self::PodmanDesktop => podman_desktop::run(ctx),
            Self::Kube => kube::run(ctx),
            Self::Prompt => prompt::run(ctx),
            Self::Theme => theme::run(ctx),
            Self::ShellEnv => shell_env::run(ctx),
        }
    }

    /// Whether the step exists on this platform at all.
    #[must_use]
    pub fn supports(self, platform: &Platform) -> bool {
        match self {
            Self::Git
            | Self::GitHubCli
            | Self::BuildTools
            | Self::Uv
            | Self::Rust
            | Self::DotNet
            | Self::Protobuf
            | Self::Node
            | Self::Tauri
            | Self::Podman
            | Self::Theme => true,
            Self::SystemUpgrade | Self::Zsh | Self::Clipboard | Self::Kube | Self::ShellEnv => {
                platform.is_linux()
            }
            Self::Wsl | Self::PodmanDesktop | Self::Prompt => platform.is_windows(),
        }
    }

    /// Whether the options ask for this step.
    #[must_use]
    pub fn wanted(self, args: &CliArgs) -> bool {
        match self {
            Self::SystemUpgrade => args.upgrades_system(),
            Self::Theme | Self::ShellEnv => args.manages_config_files(),
            Self::Git
            | Self::GitHubCli
            | Self::BuildTools
            | Self::Zsh
            | Self::Clipboard
            | Self::Uv
            | Self::Rust
            | Self::DotNet
            | Self::Protobuf
            | Self::Node
            | Self::Tauri
            | Self::Wsl
            | Self::Podman
            | Self::PodmanDesktop
            | Self::Kube
            | Self::Prompt => true,
        }
    }

    /// Whether the step can follow release candidates / previews (`--prerelease`) here.
    #[must_use]
    pub fn offers_prerelease(self, platform: &Platform) -> bool {
        match self {
            Self::Rust | Self::DotNet => true,
            Self::Protobuf => platform.is_linux(),
            Self::Wsl => platform.is_windows(),
            Self::SystemUpgrade
            | Self::Git
            | Self::GitHubCli
            | Self::BuildTools
            | Self::Zsh
            | Self::Clipboard
            | Self::Uv
            | Self::Node
            | Self::Tauri
            | Self::Podman
            | Self::PodmanDesktop
            | Self::Kube
            | Self::Prompt
            | Self::Theme
            | Self::ShellEnv => false,
        }
    }

    /// Steps that keep shared state consistent run even when `--only` names others.
    #[must_use]
    pub fn always_runs(self) -> bool {
        match self {
            Self::ShellEnv => true,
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
            | Self::Node
            | Self::Tauri
            | Self::Wsl
            | Self::Podman
            | Self::PodmanDesktop
            | Self::Kube
            | Self::Prompt
            | Self::Theme => false,
        }
    }
}
