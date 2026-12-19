use crate::options::THEME_SLUGS;
use crate::options::palette::Palette;

/// How one devsetup option is spelled on its command line.
#[derive(Debug, Clone, Copy)]
pub enum OptionKind {
    /// Passed when its state differs from `default_on`; `--no-aspire` is a flag whose
    /// screen label reads "Aspire CLI", on by default.
    Flag {
        flag: &'static str,
        default_on: bool,
    },
    /// Passed with its value when that differs from `default`.
    Value {
        flag: &'static str,
        default: &'static str,
    },
    /// One of a fixed list, cycled with space; starts on the theme the last run applied
    /// (else the first) and is passed when changed from that.
    Choice {
        flag: &'static str,
        choices: &'static [&'static str],
    },
}

#[derive(Debug, Clone, Copy)]
pub struct OptionSpec {
    pub label: &'static str,
    pub kind: OptionKind,
    /// Whether the dry-run scan gets it too; the scan sets its own mode and log dir.
    pub scanned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionValue {
    Flag(bool),
    Value(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Scan,
    Run,
}

const fn flag(label: &'static str, flag: &'static str, default_on: bool) -> OptionSpec {
    OptionSpec {
        label,
        kind: OptionKind::Flag { flag, default_on },
        scanned: true,
    }
}

const fn value(label: &'static str, flag: &'static str, default: &'static str) -> OptionSpec {
    OptionSpec {
        label,
        kind: OptionKind::Value { flag, default },
        scanned: true,
    }
}

pub const DRY_RUN: usize = 0;

/// Every devsetup option the plan screen offers, in screen order.
pub const SPECS: [OptionSpec; 14] = [
    OptionSpec {
        scanned: false,
        ..flag("dry run", "--dry-run", false)
    },
    flag("skip updates", "--skip-updates", false),
    flag("force reinstall", "--force", false),
    flag("tools only (no config)", "--no-config", false),
    flag("system upgrade · linux", "--system-upgrade", false),
    flag("Aspire CLI", "--no-aspire", true),
    flag("corepack + pnpm", "--no-corepack", true),
    flag("zsh login shell · linux", "--no-chsh", true),
    flag("kube scaffold contexts", "--no-kube-scaffold", true),
    value("node version", "--node-version", "latest"),
    value("dotnet channel", "--dotnet-channel", "latest"),
    value("min protoc", "--min-protoc", "33.0"),
    OptionSpec {
        label: "terminal theme",
        kind: OptionKind::Choice {
            flag: "--theme",
            choices: &THEME_SLUGS,
        },
        scanned: true,
    },
    OptionSpec {
        scanned: false,
        ..value("log dir", "--log-dir", "")
    },
];

impl OptionSpec {
    fn default_value(&self, saved_theme: Option<&Palette>) -> OptionValue {
        match self.kind {
            OptionKind::Flag { default_on, .. } => OptionValue::Flag(default_on),
            OptionKind::Value { default, .. } => OptionValue::Value(default.into()),
            OptionKind::Choice { choices, .. } => {
                let saved = saved_theme
                    .map(|palette| palette.slug())
                    .filter(|slug| choices.contains(slug));
                OptionValue::Value(saved.unwrap_or(choices[0]).into())
            }
        }
    }

    /// The command-line words for `value`; nothing while it still equals `start`.
    fn args(&self, value: &OptionValue, start: &OptionValue) -> Vec<String> {
        if let (OptionKind::Choice { flag, .. }, OptionValue::Value(text)) = (self.kind, value) {
            return if value == start {
                Vec::new()
            } else {
                vec![flag.into(), text.clone()]
            };
        }
        match (self.kind, value) {
            (OptionKind::Flag { flag, default_on }, OptionValue::Flag(on)) if *on != default_on => {
                vec![flag.into()]
            }
            (OptionKind::Value { flag, default }, OptionValue::Value(text))
                if text != default && !text.is_empty() =>
            {
                vec![flag.into(), text.clone()]
            }
            _ => Vec::new(),
        }
    }
}

/// The current state of every option in `SPECS`, by index.
#[derive(Debug, Clone)]
pub struct RunOptions {
    values: Vec<OptionValue>,
    /// What each option started as; a choice is passed only once it differs from this.
    start: Vec<OptionValue>,
}

impl RunOptions {
    /// `saved_theme` is the one the last run applied.
    pub fn new(saved_theme: Option<&Palette>) -> Self {
        let start: Vec<OptionValue> = SPECS
            .iter()
            .map(|spec| spec.default_value(saved_theme))
            .collect();
        Self {
            values: start.clone(),
            start,
        }
    }

    pub fn args(&self, purpose: Purpose) -> Vec<String> {
        SPECS
            .iter()
            .zip(self.values.iter().zip(&self.start))
            .filter(|(spec, _)| purpose == Purpose::Run || spec.scanned)
            .flat_map(|(spec, (value, start))| spec.args(value, start))
            .collect()
    }

    pub fn value(&self, index: usize) -> &OptionValue {
        &self.values[index]
    }

    pub fn toggle(&mut self, index: usize) {
        if let OptionValue::Flag(on) = &mut self.values[index] {
            *on = !*on;
        }
    }

    /// Moves a choice option to its next value, wrapping around.
    pub fn cycle(&mut self, index: usize) {
        let (OptionKind::Choice { choices, .. }, OptionValue::Value(current)) =
            (SPECS[index].kind, &mut self.values[index])
        else {
            return;
        };
        let next = choices
            .iter()
            .position(|choice| choice == current)
            .map_or(0, |at| (at + 1) % choices.len());
        *current = choices[next].into();
    }

    pub fn is_choice(index: usize) -> bool {
        matches!(SPECS[index].kind, OptionKind::Choice { .. })
    }

    pub fn set_text(&mut self, index: usize, text: String) {
        if let OptionValue::Value(current) = &mut self.values[index] {
            *current = text;
        }
    }

    pub fn dry_run(&self) -> bool {
        self.values[DRY_RUN] == OptionValue::Flag(true)
    }

    pub fn scanned(index: usize) -> bool {
        SPECS[index].scanned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::CliArgs;

    #[test]
    fn defaults_pass_nothing() {
        assert!(RunOptions::new(None).args(Purpose::Run).is_empty());
    }

    #[test]
    fn inverted_flags_and_values_are_passed_when_changed() {
        let mut options = RunOptions::new(None);
        options.toggle(5);
        options.set_text(9, "lts".into());
        assert_eq!(
            options.args(Purpose::Run),
            ["--no-aspire", "--node-version", "lts"]
        );
    }

    #[test]
    fn the_command_line_knows_every_option() {
        for spec in SPECS {
            let changed = match spec.kind {
                OptionKind::Flag { default_on, .. } => OptionValue::Flag(!default_on),
                OptionKind::Choice { choices, .. } => OptionValue::Value(choices[1].into()),
                OptionKind::Value { flag, .. } => {
                    let value = match flag {
                        "--node-version" => "lts",
                        "--dotnet-channel" => "10",
                        "--min-protoc" => "34.0",
                        _ => "logs",
                    };
                    OptionValue::Value(value.into())
                }
            };
            let args = spec.args(&changed, &spec.default_value(None));
            assert!(!args.is_empty(), "{}", spec.label);
            assert!(CliArgs::parse(args).is_ok(), "{}", spec.label);
        }
    }

    #[test]
    fn theme_cycles_and_wraps() {
        let theme = SPECS
            .iter()
            .position(|spec| spec.label == "terminal theme")
            .unwrap();
        let mut options = RunOptions::new(None);
        let OptionValue::Value(first) = options.value(theme).clone() else {
            panic!("theme is a choice")
        };
        let at = THEME_SLUGS.iter().position(|slug| *slug == first).unwrap();
        options.cycle(theme);
        assert_eq!(
            options.args(Purpose::Run),
            ["--theme", THEME_SLUGS[(at + 1) % THEME_SLUGS.len()]]
        );
        (1..THEME_SLUGS.len()).for_each(|_| options.cycle(theme));
        assert!(options.args(Purpose::Run).is_empty());
    }

    #[test]
    fn scan_leaves_out_mode_and_log_dir() {
        let mut options = RunOptions::new(None);
        options.toggle(DRY_RUN);
        options.set_text(13, "/tmp/logs".into());
        assert!(options.args(Purpose::Scan).is_empty());
        assert_eq!(
            options.args(Purpose::Run),
            ["--dry-run", "--log-dir", "/tmp/logs"]
        );
    }
}
