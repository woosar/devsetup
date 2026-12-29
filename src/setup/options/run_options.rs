use crate::options::palette::Palette;
use crate::options::{RunMode, THEME_SLUGS};
use crate::setup::options::option_value::Switch;
use crate::setup::options::run_option::{OptionScope, RunOption};
use crate::setup::options::text_kind::TextKind;

/// Every option of the plan, in the order it is shown.
#[derive(Debug, Clone)]
pub struct RunOptions(Vec<RunOption>);

/// What the arguments are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Check,
    Run,
}

const DRY_RUN: usize = 0;

impl RunOptions {
    /// `saved_theme` is the one the last run applied.
    #[must_use]
    pub fn new(saved_theme: Option<&Palette>) -> Self {
        use Switch::{Off, On};
        let theme = saved_theme.map(Palette::slug);
        Self(vec![
            RunOption::flag("dry run", "--dry-run", Off).only_for_runs(),
            RunOption::flag("skip updates", "--skip-updates", Off),
            RunOption::flag("force reinstall", "--force", Off),
            RunOption::flag("tools only (no config)", "--no-config", Off),
            RunOption::flag("system upgrade · linux", "--system-upgrade", Off),
            RunOption::flag("Aspire CLI", "--no-aspire", On),
            RunOption::flag("corepack + pnpm", "--no-corepack", On),
            RunOption::flag("zsh login shell · linux", "--no-chsh", On),
            RunOption::flag("kube scaffold contexts", "--no-kube-scaffold", On),
            RunOption::text(
                "node version",
                "--node-version",
                TextKind::NodeVersion,
                "latest",
            ),
            RunOption::text(
                "dotnet channel",
                "--dotnet-channel",
                TextKind::DotNetChannel,
                "latest",
            ),
            RunOption::text("min protoc", "--min-protoc", TextKind::Version, "33.0"),
            RunOption::choice("terminal theme", "--theme", &THEME_SLUGS, theme),
            RunOption::text("log dir", "--log-dir", TextKind::Directory, "").only_for_runs(),
        ])
    }

    pub fn iter(&self) -> impl Iterator<Item = &RunOption> {
        self.0.iter()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut RunOption> {
        self.0.get_mut(index)
    }

    #[must_use]
    pub fn mode(&self) -> RunMode {
        if self.0[DRY_RUN].is_on() {
            RunMode::DryRun
        } else {
            RunMode::Apply
        }
    }

    pub fn toggle_dry_run(&mut self) {
        self.0[DRY_RUN].change();
    }

    #[must_use]
    pub fn args(&self, purpose: Purpose) -> Vec<String> {
        self.iter()
            .filter(|option| purpose == Purpose::Run || option.scope() == OptionScope::CheckAndRun)
            .flat_map(RunOption::args)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::CliArgs;
    use crate::setup::options::{OptionChange, OptionValue};

    const ASPIRE: usize = 5;
    const NODE_VERSION: usize = 9;
    const THEME: usize = 12;
    const LOG_DIR: usize = 13;

    fn options() -> RunOptions {
        RunOptions::new(None)
    }

    #[test]
    fn defaults_pass_nothing() {
        assert!(options().args(Purpose::Run).is_empty());
    }

    #[test]
    fn inverted_flags_and_values_are_passed_when_changed() {
        let mut options = options();
        options.0[ASPIRE].change();
        options.0[NODE_VERSION].set_text("lts").unwrap();
        assert_eq!(
            options.args(Purpose::Run),
            ["--no-aspire", "--node-version", "lts"]
        );
    }

    #[test]
    fn the_command_line_knows_every_option() {
        for mut option in options().0 {
            if let OptionChange::NeedsText(_) = option.change() {
                let text = match option.label() {
                    "node version" => "lts",
                    "dotnet channel" => "10",
                    "min protoc" => "34.0",
                    _ => "logs",
                };
                option.set_text(text).unwrap();
            }
            let args = option.args();
            assert!(!args.is_empty(), "{}", option.label());
            assert!(CliArgs::parse(args).is_ok(), "{}", option.label());
        }
    }

    #[test]
    fn theme_cycles_and_wraps() {
        let mut options = options();
        options.0[THEME].change();
        assert_eq!(options.args(Purpose::Run), ["--theme", THEME_SLUGS[1]]);
        (1..THEME_SLUGS.len()).for_each(|_| drop(options.0[THEME].change()));
        assert!(options.args(Purpose::Run).is_empty());
    }

    #[test]
    fn a_theme_can_be_chosen_directly() {
        let mut options = options();
        options.0[THEME].choose("nord");
        assert_eq!(options.args(Purpose::Run), ["--theme", "nord"]);
        options.0[THEME].choose("solarized");
        assert_eq!(options.args(Purpose::Run), ["--theme", "nord"]);
    }

    #[test]
    fn theme_starts_on_the_saved_one() {
        let saved = crate::options::palette::find("nord");
        let options = RunOptions::new(saved);
        assert!(matches!(
            options.0[THEME].value(),
            OptionValue::Choice { now: "nord", .. }
        ));
        assert!(options.args(Purpose::Run).is_empty());
    }

    #[test]
    fn a_check_leaves_out_mode_and_log_dir() {
        let mut options = options();
        options.toggle_dry_run();
        assert_eq!(options.mode(), RunMode::DryRun);
        options.0[LOG_DIR].set_text("/tmp/logs").unwrap();
        assert!(options.args(Purpose::Check).is_empty());
        assert_eq!(
            options.args(Purpose::Run),
            ["--dry-run", "--log-dir", "/tmp/logs"]
        );
    }
}
