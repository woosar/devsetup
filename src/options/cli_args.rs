use anyhow::{Result, anyhow};
use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};

use crate::options::command_line::CommandLine;
use crate::options::modes::{
    Action, ConfigFiles, Downloads, LogTarget, OptionalPart, RunMode, SystemUpgrade, Updates,
};
use crate::options::palette::{self, Palette};
use crate::options::steps::{PrereleaseSteps, SelectionConflict, StepSelection, Track};
use crate::options::versions::{DotNetChannel, NodeRequest};
use crate::step::Step;
use crate::system::{Environment, Version};

/// What one start of devsetup should do, read from the command line once.
#[derive(Debug, Clone)]
pub struct CliArgs {
    action: Action,
    selection: StepSelection,
    mode: RunMode,
    updates: Updates,
    downloads: Downloads,
    config_files: ConfigFiles,
    system_upgrade: SystemUpgrade,
    prerelease: PrereleaseSteps,
    node: NodeRequest,
    dotnet: DotNetChannel,
    min_protoc: Version,
    left_out: Vec<OptionalPart>,
    /// `None` keeps the last applied theme.
    theme: Option<&'static Palette>,
    log: LogTarget,
}

impl CliArgs {
    /// The help text.
    #[must_use]
    pub fn usage() -> String {
        CommandLine::command().render_help().to_string()
    }

    /// Returns `None` when help was requested.
    pub fn parse(args: Vec<String>) -> Result<Option<Self>> {
        match CommandLine::try_parse_from(args) {
            Ok(line) => Ok(Some(line.try_into()?)),
            Err(err) if err.kind() == ErrorKind::DisplayHelp => Ok(None),
            Err(err) => Err(anyhow!(first_paragraph(&err.to_string()))),
        }
    }

    #[must_use]
    pub fn action(&self) -> Action {
        self.action
    }

    #[must_use]
    pub fn selection(&self) -> &StepSelection {
        &self.selection
    }

    #[must_use]
    pub fn is_dry_run(&self) -> bool {
        self.mode == RunMode::DryRun
    }

    #[must_use]
    pub fn skips_updates(&self) -> bool {
        self.updates == Updates::Skip
    }

    /// Whether downloaded tools and generated files are replaced even if they are current.
    #[must_use]
    pub fn forces_downloads(&self) -> bool {
        self.downloads == Downloads::Always
    }

    /// Whether config files, shell rc files and the login shell may be changed.
    #[must_use]
    pub fn manages_config_files(&self) -> bool {
        self.config_files == ConfigFiles::Managed
    }

    #[must_use]
    pub fn upgrades_system(&self) -> bool {
        self.system_upgrade == SystemUpgrade::First
    }

    #[must_use]
    pub fn includes(&self, part: OptionalPart) -> bool {
        !self.left_out.contains(&part)
    }

    #[must_use]
    pub fn prerelease(&self) -> &PrereleaseSteps {
        &self.prerelease
    }

    /// Which releases the step follows.
    #[must_use]
    pub fn track(&self, step: Step) -> Track {
        self.prerelease.track(step)
    }

    #[must_use]
    pub fn node(&self) -> &NodeRequest {
        &self.node
    }

    #[must_use]
    pub fn dotnet(&self) -> DotNetChannel {
        self.dotnet
    }

    #[must_use]
    pub fn min_protoc(&self) -> &Version {
        &self.min_protoc
    }

    #[must_use]
    pub fn log(&self) -> &LogTarget {
        &self.log
    }

    /// The theme `--theme` picked, else the last applied one, else Osaka Jade.
    #[must_use]
    pub fn palette(&self, env: &Environment) -> &'static Palette {
        self.theme
            .or_else(|| palette::saved(env))
            .unwrap_or(&palette::OSAKA_JADE)
    }
}

/// clap's message without its `error:` and the hints after it, so that it fits into a line of
/// the interactive screen.
#[must_use]
fn first_paragraph(message: &str) -> String {
    let message = message.strip_prefix("error: ").unwrap_or(message);
    message
        .split("\n\n")
        .next()
        .unwrap_or(message)
        .trim_end()
        .to_string()
}

impl TryFrom<CommandLine> for CliArgs {
    type Error = SelectionConflict;

    fn try_from(line: CommandLine) -> Result<Self, Self::Error> {
        fn either<T>(is_given: bool, given: T, default: T) -> T {
            if is_given { given } else { default }
        }
        let left_out = [
            (line.no_aspire, OptionalPart::Aspire),
            (line.no_corepack, OptionalPart::Corepack),
            (line.no_chsh, OptionalPart::LoginShell),
            (line.no_kube_scaffold, OptionalPart::KubeScaffold),
        ];
        Ok(Self {
            action: either(line.list, Action::List, Action::Run),
            selection: StepSelection::new(line.only, line.skip)?,
            mode: either(line.dry_run, RunMode::DryRun, RunMode::Apply),
            updates: either(line.skip_updates, Updates::Skip, Updates::Install),
            downloads: either(line.force, Downloads::Always, Downloads::WhenOutdated),
            config_files: either(line.no_config, ConfigFiles::Untouched, ConfigFiles::Managed),
            system_upgrade: either(
                line.system_upgrade,
                SystemUpgrade::First,
                SystemUpgrade::Skip,
            ),
            prerelease: line.prerelease.unwrap_or_default(),
            node: line.node_version.unwrap_or_default(),
            dotnet: line.dotnet_channel.unwrap_or_default(),
            min_protoc: line.min_protoc.unwrap_or_else(default_min_protoc),
            left_out: left_out
                .into_iter()
                .filter_map(|(is_left_out, part)| is_left_out.then_some(part))
                .collect(),
            theme: line.theme,
            log: match line.log_dir {
                _ if line.no_log => LogTarget::Off,
                Some(dir) => LogTarget::Dir(dir),
                None => LogTarget::DefaultDir,
            },
        })
    }
}

/// gRPC toolchains break silently against an older protoc.
#[must_use]
fn default_min_protoc() -> Version {
    "33.0".parse().expect("33.0 is a version: digits and a dot")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn try_parse(options: &[&str]) -> Result<Option<CliArgs>> {
        CliArgs::parse(options.iter().map(ToString::to_string).collect())
    }

    fn parse(options: &[&str]) -> CliArgs {
        try_parse(options).unwrap().unwrap()
    }

    fn error(options: &[&str]) -> String {
        try_parse(options).unwrap_err().to_string()
    }

    #[test]
    fn without_options_everything_is_at_its_default() {
        let args = parse(&[]);
        assert_eq!(args.action(), Action::Run);
        assert_eq!(*args.selection(), StepSelection::All);
        assert!(!args.is_dry_run() && !args.skips_updates() && !args.forces_downloads());
        assert!(args.manages_config_files() && !args.upgrades_system());
        assert!(args.includes(OptionalPart::Aspire) && args.includes(OptionalPart::Corepack));
        assert!(args.includes(OptionalPart::LoginShell));
        assert!(args.includes(OptionalPart::KubeScaffold));
        assert_eq!(args.track(Step::Rust), Track::Stable);
        assert_eq!(*args.node(), NodeRequest::Latest);
        assert_eq!(args.dotnet(), DotNetChannel::Latest);
        assert_eq!(args.min_protoc().as_str(), "33.0");
        assert_eq!(*args.log(), LogTarget::DefaultDir);
        assert_eq!(args.palette(&Environment::default()).slug(), "osaka-jade");
    }

    #[test]
    fn every_switch_changes_its_own_setting() {
        assert_eq!(parse(&["--list"]).action(), Action::List);
        assert!(parse(&["--dry-run"]).is_dry_run());
        assert!(parse(&["--skip-updates"]).skips_updates());
        assert!(parse(&["--force"]).forces_downloads());
        assert!(!parse(&["--no-config"]).manages_config_files());
        assert!(!parse(&["--tools-only"]).manages_config_files());
        assert!(parse(&["--system-upgrade"]).upgrades_system());
        assert!(!parse(&["--no-aspire"]).includes(OptionalPart::Aspire));
        assert!(!parse(&["--no-corepack"]).includes(OptionalPart::Corepack));
        assert!(!parse(&["--no-chsh"]).includes(OptionalPart::LoginShell));
        assert!(!parse(&["--no-kube-scaffold"]).includes(OptionalPart::KubeScaffold));
        assert_eq!(
            *parse(&["--no-log", "--log-dir", "logs"]).log(),
            LogTarget::Off
        );
        assert!(try_parse(&["--plain"]).unwrap().is_some());
    }

    #[test]
    fn values_are_read_into_their_types() {
        let args = parse(&["--node-version", "lts", "--dotnet-channel", "10"]);
        assert_eq!(*args.node(), NodeRequest::Lts);
        assert_eq!(args.dotnet(), DotNetChannel::Major(10));
        assert_eq!(parse(&["--min-protoc", "34"]).min_protoc().as_str(), "34");
        assert_eq!(
            *parse(&["--log-dir", "logs"]).log(),
            LogTarget::Dir(PathBuf::from("logs"))
        );
    }

    #[test]
    fn the_last_of_a_repeated_option_counts() {
        let twice = [
            "--dry-run",
            "--dry-run",
            "--node-version=lts",
            "--node-version=latest",
        ];
        let args = parse(&twice);
        assert!(args.is_dry_run());
        assert_eq!(*args.node(), NodeRequest::Latest);
    }

    #[test]
    fn prerelease_takes_ids_or_all() {
        let some = parse(&["--prerelease", "dotnet,Rust"]);
        assert_eq!(some.track(Step::DotNet), Track::Prerelease);
        assert_eq!(some.track(Step::Rust), Track::Prerelease);
        assert_eq!(some.track(Step::Wsl), Track::Stable);
        let all = parse(&["--prerelease", "all"]);
        assert_eq!(all.track(Step::Wsl), Track::Prerelease);
    }

    #[test]
    fn only_and_skip_take_step_ids() {
        let only = parse(&["--only", "git, Shell-Env"]);
        assert_eq!(only.selection().named(), [Step::Git, Step::ShellEnv]);
        assert!(only.selection().selects(Step::Git) && !only.selection().selects(Step::Uv));
        let skip = parse(&["--skip", "podman"]);
        assert!(!skip.selection().selects(Step::Podman));
        assert!(skip.selection().selects(Step::PodmanDesktop));
    }

    #[test]
    fn only_needs_a_step_and_excludes_skip() {
        for empty in ["", " , "] {
            assert!(error(&["--only", empty]).contains("at least one step"));
            assert_eq!(*parse(&["--skip", empty]).selection(), StepSelection::All);
        }
        assert_eq!(
            error(&["--only", "git", "--skip", "uv"]),
            "--only and --skip cannot be combined"
        );
    }

    #[test]
    fn an_unknown_step_is_an_error_in_every_option() {
        for option in ["--only", "--skip", "--prerelease"] {
            assert!(error(&[option, "git,gti"]).contains("unknown step 'gti'; available: system"));
        }
    }

    #[test]
    fn wrong_values_are_rejected_in_one_line_with_a_hint() {
        for (option, value, hint) in [
            ("--node-version", "22", "'latest', 'lts'"),
            ("--dotnet-channel", "10.0.1xx", "a major version"),
            ("--min-protoc", "new", "not a version"),
            ("--theme", "solarized", "choose one of: osaka-jade"),
        ] {
            let error = error(&[option, value]);
            assert!(error.contains(hint) && !error.contains('\n'), "{error}");
        }
        assert!(error(&["--bogus"]).contains("--bogus"));
        assert!(error(&["--only"]).contains("--only"));
    }

    #[test]
    fn theme_ignores_capitals() {
        let args = parse(&["--theme", "Gruvbox"]);
        assert_eq!(args.palette(&Environment::default()).slug(), "gruvbox");
    }

    #[test]
    fn help_is_no_run() {
        for option in ["-h", "--help"] {
            assert!(try_parse(&[option]).unwrap().is_none());
        }
        assert!(CliArgs::usage().contains("--tools-only"));
    }
}
