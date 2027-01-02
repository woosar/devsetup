use devsetup::{RunOption, Step};

/// Where the window shows an option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionPlace {
    /// With the step it belongs to.
    Step(Step),
    /// With the options of the whole run.
    RunSettings,
    /// It only does something on Linux, and this isn't Linux.
    Hidden,
}

impl OptionPlace {
    #[must_use]
    pub fn of(option: &RunOption) -> Self {
        let linux_only = |step| {
            if cfg!(target_os = "linux") {
                Self::Step(step)
            } else {
                Self::Hidden
            }
        };
        match option.spelling() {
            "--system-upgrade" => linux_only(Step::SystemUpgrade),
            "--no-chsh" => linux_only(Step::Zsh),
            "--no-kube-scaffold" => linux_only(Step::Kube),
            "--node-version" | "--no-corepack" => Self::Step(Step::Node),
            "--dotnet-channel" | "--no-aspire" => Self::Step(Step::DotNet),
            "--min-protoc" => Self::Step(Step::Protobuf),
            "--theme" => Self::Step(Step::Theme),
            // Also a new option that nobody gave a place yet, so that it can be reached.
            _ => Self::RunSettings,
        }
    }
}

#[cfg(test)]
mod tests {
    use devsetup::RunOptions;

    use super::*;

    #[test]
    fn only_options_of_the_whole_run_are_in_the_run_settings() {
        let options = RunOptions::new(None);
        let settings: Vec<&str> = options
            .iter()
            .filter(|option| OptionPlace::of(option) == OptionPlace::RunSettings)
            .map(RunOption::spelling)
            .collect();
        assert_eq!(
            settings,
            [
                "--dry-run",
                "--skip-updates",
                "--force",
                "--no-config",
                "--log-dir"
            ]
        );
    }

    #[test]
    fn linux_options_are_only_offered_there() {
        let options = RunOptions::new(None);
        let hidden = options
            .iter()
            .filter(|option| OptionPlace::of(option) == OptionPlace::Hidden)
            .count();
        assert_eq!(hidden, if cfg!(target_os = "linux") { 0 } else { 3 });
    }
}
