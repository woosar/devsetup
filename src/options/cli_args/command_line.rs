use std::path::PathBuf;

use clap::Parser;

use crate::options::cli_args::CliArgs;
use crate::options::modes::{
    Action, ConfigFiles, Downloads, LogTarget, OptionalPart, RunMode, SystemUpgrade, Updates,
};
use crate::options::palette::{self, Palette};
use crate::options::steps::{PrereleaseSteps, SelectionConflict, StepList, StepSelection};
use crate::options::versions::{DotNetChannel, NodeRequest};
use crate::system::Version;

const ABOUT: &str = "\
Installs, updates and configures the development toolchain for this machine.
Detects Windows, Ubuntu/Debian (incl. WSL) and Arch/Omarchy and runs the steps that
apply there. Every step is idempotent: re-running only changes what is missing or outdated.

Without options, in a terminal, it opens an interactive screen: it checks what each step
would do, lets you pick steps and options, runs them live and shows the summary.

Windows gets the Windows tools, plus WSL, Podman and Podman Desktop installed but nothing
started: no distro, no podman machine. For the Linux setup inside WSL, run the Linux build
of devsetup there.";

const AFTER_HELP: &str = "\
Configs are baked into this binary (p10k, oh-my-posh theme, PowerShell profile) and are
enforced on every run: a file that differs is backed up and replaced, and ~/.zshrc and
~/.bashrc are patched to load them. Use --no-config on machines where you only want upgrades.

Linux: run as your normal user, not with sudo. Steps that need root (system packages,
chsh) call sudo themselves; everything else installs into your home directory.

Exit codes: 0 = success, 1 = a step failed or an option is wrong, 2 = prerequisites missing";

/// The options as they are written on the command line. clap reads them and builds the help
/// from them. Everything else works with `CliArgs`, which is made from this.
#[derive(Debug, Parser)]
#[command(
    name = "devsetup",
    about = ABOUT,
    after_help = AFTER_HELP,
    no_binary_name = true,
    args_override_self = true
)]
pub struct CommandLine {
    /// Plain text output even without other options
    // Any option means the command line; this one only says so.
    #[arg(long = "plain")]
    _plain: bool,

    /// Show the steps for this platform and exit
    #[arg(long)]
    list: bool,

    /// Run only these steps (see --list)
    #[arg(long, value_name = "a,b,...", value_parser = StepList::at_least_one)]
    only: Option<StepList>,

    /// Run everything except these steps
    #[arg(long, value_name = "a,b,...")]
    skip: Option<StepList>,

    /// Report what would happen, change nothing
    #[arg(long)]
    dry_run: bool,

    /// Install what is missing, leave installed tools alone
    #[arg(long)]
    skip_updates: bool,

    #[arg(
        long,
        visible_alias = "tools-only",
        help = "Only install and upgrade tools; leave every config file,\n\
                shell rc and the login shell untouched"
    )]
    no_config: bool,

    #[arg(
        long,
        help = "Reinstall downloaded tools and regenerate files even when\n\
                they are already current"
    )]
    force: bool,

    /// Linux: run a full 'apt upgrade' / 'pacman -Syu' first
    #[arg(long)]
    system_upgrade: bool,

    #[arg(
        long,
        value_name = "a,b,...|all",
        help = "Follow release candidates / previews instead of the latest\n\
                stable release for these steps (--list marks which offer one)"
    )]
    prerelease: Option<PrereleaseSteps>,

    #[arg(
        long,
        value_name = "v",
        help = "'latest' (default), 'lts', the newest release of a line like\n\
                22 or 22.14, or an exact version like 22.14.0"
    )]
    node_version: Option<NodeRequest>,

    #[arg(
        long,
        value_name = "major",
        help = ".NET SDK major version to keep current, or 'latest' for the\n\
                newest one (default; a preview major with --prerelease dotnet)"
    )]
    dotnet_channel: Option<DotNetChannel>,

    /// Fail the protobuf step below this protoc (default 33.0)
    #[arg(long, value_name = "version")]
    min_protoc: Option<Version>,

    /// Skip the Aspire CLI and templates
    #[arg(long)]
    no_aspire: bool,

    /// Skip corepack and pnpm
    #[arg(long)]
    no_corepack: bool,

    /// Linux: do not make zsh the login shell
    #[arg(long)]
    no_chsh: bool,

    /// Linux: do not create the two offline test contexts
    #[arg(long)]
    no_kube_scaffold: bool,

    #[arg(
        long,
        value_name = "name",
        value_parser = theme,
        help = "Colour theme: osaka-jade, tokyo-night, catppuccin, gruvbox,\n\
                nord or rose-pine (default: the last one applied, else\n\
                osaka-jade). Written to ~/.config/devsetup/theme.ps1 / theme.sh,\n\
                which PowerShell / zsh / bash load; `theme <name>` in those\n\
                shells switches it"
    )]
    theme: Option<&'static Palette>,

    #[arg(
        long,
        value_name = "dir",
        help = "Where the full run log (transcript) goes\n(default ~/dev_install_logs)"
    )]
    log_dir: Option<PathBuf>,

    /// Do not write a run log
    #[arg(long)]
    no_log: bool,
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
            // Only known to `CliArgs::parse`, which fills it in.
            given: Vec::new(),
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

fn theme(name: &str) -> Result<&'static Palette, String> {
    palette::find(name).ok_or_else(|| format!("choose one of: {}", palette::SLUGS.join(", ")))
}
