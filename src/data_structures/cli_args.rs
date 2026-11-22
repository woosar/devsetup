use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};

use crate::data_structures::palette;

const USAGE: &str = "\
usage: devsetup [options]

Installs, updates and configures the development toolchain for this machine.
Detects Windows, Ubuntu/Debian (incl. WSL) and Arch/Omarchy and runs the steps that
apply there. Every step is idempotent: re-running only changes what is missing or outdated.

Without options, in a terminal, it opens an interactive screen: it checks what each step
would do, lets you pick steps and options, runs them live and shows the summary.

Windows gets the Windows tools, plus WSL, Podman and Podman Desktop installed but nothing
started: no distro, no podman machine. For the Linux setup inside WSL, run the Linux build
of devsetup there.

options:
  --plain                    plain text output even without other options
  --list                     show the steps for this platform and exit
  --only <a,b,...>           run only these steps (see --list)
  --skip <a,b,...>           run everything except these steps
  --dry-run                  report what would happen, change nothing
  --skip-updates             install what is missing, leave installed tools alone
  --no-config, --tools-only  only install and upgrade tools; leave every config file,
                             shell rc and the login shell untouched
  --force                    reinstall downloaded tools and regenerate files even when
                             they are already current
  --system-upgrade           Linux: run a full 'apt upgrade' / 'pacman -Syu' first
  --prerelease <a,b,...|all> follow release candidates / previews instead of the latest
                             stable release for these steps (--list marks which offer one)

  --node-version <v>         'latest' (default), 'lts' or an exact version like 22.14.0
  --dotnet-channel <major>   .NET SDK major version to keep current, or 'latest' for the
                             newest one (default; a preview major with --prerelease dotnet)
  --min-protoc <version>     fail the protobuf step below this protoc (default 33.0)
  --no-aspire                skip the Aspire CLI and templates
  --no-corepack              skip corepack and pnpm
  --no-chsh                  Linux: do not make zsh the login shell
  --no-kube-scaffold         Linux: do not create the two offline test contexts
  --theme <name>             colour theme: osaka-jade, tokyo-night, catppuccin, gruvbox,
                             nord or rose-pine (default: the last one applied, else
                             osaka-jade). Written to ~/.config/devsetup/theme.ps1 / theme.sh,
                             which PowerShell / zsh / bash load; `theme <name>` in those
                             shells switches it

  --log-dir <dir>            where the full run log (transcript) goes
                             (default ~/dev_install_logs)
  --no-log                   do not write a run log
  -h, --help                 show this help

Configs are baked into this binary (p10k, oh-my-posh theme, PowerShell profile) and are
enforced on every run: a file that differs is backed up and replaced, and ~/.zshrc and
~/.bashrc are patched to load them. Use --no-config on machines where you only want upgrades.

Linux: run as your normal user, not with sudo. Steps that need root (system packages,
chsh) call sudo themselves; everything else installs into your home directory.

exit codes: 0 = success, 1 = a step failed, 2 = prerequisites missing";

/// `--prerelease all`.
const ALL: &str = "all";

#[derive(Debug)]
pub struct CliArgs {
    pub list: bool,
    pub only: Vec<String>,
    pub skip: Vec<String>,
    pub dry_run: bool,
    pub skip_updates: bool,
    pub force: bool,
    /// Tools only: no config files, rc edits or login-shell change.
    pub no_config: bool,
    pub system_upgrade: bool,
    /// Step ids that follow prereleases; `all` means every step that offers them.
    pub prerelease: Vec<String>,
    pub node_version: String,
    pub dotnet_channel: String,
    pub min_protoc: String,
    pub no_aspire: bool,
    pub no_corepack: bool,
    pub no_chsh: bool,
    pub no_kube_scaffold: bool,
    /// Slug of the `--theme` given (see `palette::PALETTES`), validated by `parse`; `None`
    /// keeps the last applied theme.
    pub theme: Option<String>,
    /// `None` means "use the default directory".
    pub log_dir: Option<PathBuf>,
    pub no_log: bool,
}

impl CliArgs {
    pub fn usage() -> &'static str {
        USAGE
    }

    /// Returns `None` when help was requested.
    pub fn parse(args: Vec<String>) -> Result<Option<Self>> {
        let mut parsed = Self {
            list: false,
            only: Vec::new(),
            skip: Vec::new(),
            dry_run: false,
            skip_updates: false,
            force: false,
            no_config: false,
            system_upgrade: false,
            prerelease: Vec::new(),
            node_version: "latest".into(),
            dotnet_channel: "latest".into(),
            min_protoc: "33.0".into(),
            no_aspire: false,
            no_corepack: false,
            no_chsh: false,
            no_kube_scaffold: false,
            theme: None,
            log_dir: None,
            no_log: false,
        };

        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = |name: &str| {
                args.next()
                    .with_context(|| format!("{name} needs a value\n\n{USAGE}"))
            };
            match arg.as_str() {
                "-h" | "--help" => return Ok(None),
                "--list" => parsed.list = true,
                "--only" => parsed.only = split_list(&value("--only")?),
                "--skip" => parsed.skip = split_list(&value("--skip")?),
                "--dry-run" => parsed.dry_run = true,
                "--skip-updates" => parsed.skip_updates = true,
                "--force" => parsed.force = true,
                "--no-config" | "--tools-only" => parsed.no_config = true,
                "--system-upgrade" => parsed.system_upgrade = true,
                "--prerelease" => parsed.prerelease = split_list(&value("--prerelease")?),
                "--node-version" => parsed.node_version = value("--node-version")?,
                "--dotnet-channel" => parsed.dotnet_channel = value("--dotnet-channel")?,
                "--min-protoc" => parsed.min_protoc = value("--min-protoc")?,
                "--no-aspire" => parsed.no_aspire = true,
                "--no-corepack" => parsed.no_corepack = true,
                "--no-chsh" => parsed.no_chsh = true,
                "--no-kube-scaffold" => parsed.no_kube_scaffold = true,
                "--theme" => {
                    let name = value("--theme")?;
                    let found = palette::find(&name).with_context(|| {
                        format!(
                            "unknown theme '{name}'; choose one of: {}",
                            palette::SLUGS.join(", ")
                        )
                    })?;
                    parsed.theme = Some(found.slug.into());
                }
                "--log-dir" => parsed.log_dir = Some(PathBuf::from(value("--log-dir")?)),
                "--no-log" => parsed.no_log = true,
                other => bail!("unknown option '{other}'\n\n{USAGE}"),
            }
        }
        if !parsed.only.is_empty() && !parsed.skip.is_empty() {
            bail!("--only and --skip cannot be combined");
        }
        Ok(Some(parsed))
    }

    /// Whether the step with this id was selected by `--only` / `--skip`.
    pub fn selects(&self, step_id: &str) -> bool {
        if !self.only.is_empty() {
            return self.only.iter().any(|id| id == step_id);
        }
        !self.skip.iter().any(|id| id == step_id)
    }

    /// The theme `--theme` picked, else the last applied one, else Osaka Jade.
    pub fn palette(&self) -> &'static palette::Palette {
        self.theme
            .as_deref()
            .and_then(palette::find)
            .or_else(palette::saved)
            .unwrap_or(&palette::OSAKA_JADE)
    }

    /// Whether the step with this id follows prereleases (`--prerelease`).
    pub fn prerelease(&self, step_id: &str) -> bool {
        self.prerelease.iter().any(|id| id == step_id || id == ALL)
    }
}

fn split_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|part| part.trim().to_lowercase())
        .filter(|part| !part.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prerelease_takes_ids_or_all() {
        let parse = |value: &str| {
            CliArgs::parse(vec!["--prerelease".into(), value.into()])
                .unwrap()
                .unwrap()
        };
        let some = parse("dotnet,Rust");
        assert!(some.prerelease("dotnet") && some.prerelease("rust") && !some.prerelease("wsl"));
        assert!(parse("all").prerelease("wsl"));
    }

    #[test]
    fn theme_is_validated_and_normalised() {
        let parse = |value: &str| CliArgs::parse(vec!["--theme".into(), value.into()]);
        assert_eq!(parse("Gruvbox").unwrap().unwrap().palette().slug, "gruvbox");
        assert!(parse("solarized").is_err());
        assert!(CliArgs::parse(Vec::new()).unwrap().unwrap().theme.is_none());
    }
}
