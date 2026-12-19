use std::sync::Mutex;

use anyhow::{Result, bail};

use crate::output::Reporter;
use crate::programs::{CommandOutput, Programs};
use crate::system::{self, LinuxFamily, Platform};

static WINGET_LIST_CACHE: Mutex<Vec<(String, CommandOutput)>> = Mutex::new(Vec::new());

/// winget exit codes (verified, not guessed).
const WINGET_NO_APP_FOUND: i32 = -1978335212; // 0x8A150014: package is not installed
const WINGET_INSTALLER_FAILED: i32 = -1978335226; // 0x8A150006: the package's installer exited non-zero

/// The system package manager. Package names are passed per call, since they differ
/// between managers (`Git.Git` vs `git`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Winget,
    Apt,
    Pacman,
}

impl PackageManager {
    pub fn for_platform(platform: &Platform) -> Option<Self> {
        match platform.linux_family {
            None => Some(Self::Winget),
            Some(LinuxFamily::Debian) => Some(Self::Apt),
            Some(LinuxFamily::Arch) => Some(Self::Pacman),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Winget => "winget",
            Self::Apt => "apt",
            Self::Pacman => "pacman",
        }
    }

    /// Whether this manager's database knows the package as installed.
    pub fn is_installed(self, programs: &Programs, package: &str) -> bool {
        match self {
            Self::Winget => winget_list(programs, package).is_some_and(|run| run.code == 0),
            Self::Apt => programs
                .capture("dpkg-query", &["-W", "-f=${Status}", package])
                .is_some_and(|run| run.stdout.contains("install ok installed")),
            Self::Pacman => programs
                .capture("pacman", &["-Q", package])
                .is_some_and(|run| run.code == 0),
        }
    }

    pub fn installed_version(self, programs: &Programs, package: &str) -> Option<String> {
        match self {
            Self::Winget => winget_versions(programs, package).0,
            Self::Apt => programs
                .capture("dpkg-query", &["-W", "-f=${Version}", package])
                .filter(|run| run.code == 0)
                .map(|run| run.stdout.trim().to_string()),
            Self::Pacman => programs
                .capture("pacman", &["-Q", package])
                .filter(|run| run.code == 0)
                .and_then(|run| run.stdout.split_whitespace().nth(1).map(str::to_string)),
        }
    }

    /// The newest version the manager could install, if it reports one.
    pub fn available_version(self, programs: &Programs, package: &str) -> Option<String> {
        match self {
            Self::Winget => winget_versions(programs, package).1,
            Self::Apt => programs
                .capture("apt-cache", &["policy", package])?
                .stdout
                .lines()
                .find_map(|line| {
                    line.trim()
                        .strip_prefix("Candidate:")
                        .map(|value| value.trim().to_string())
                })
                .filter(|candidate| candidate != "(none)"),
            Self::Pacman => programs
                .capture("pacman", &["-Si", package])?
                .stdout
                .lines()
                .find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    (key.trim() == "Version").then(|| value.trim().to_string())
                }),
        }
    }

    /// Whether an installed package has a newer version available.
    pub fn upgrade_available(self, programs: &Programs, package: &str, out: &Reporter) -> bool {
        match self {
            // NEVER `winget upgrade --id <pkg>` here: with a package argument it performs the
            // upgrade instead of reporting one. `winget list` is read-only and shows an
            // "Available" column exactly when a newer version exists.
            Self::Winget => {
                match winget_list(programs, package) {
                    Some(run) if run.code == 0 => winget_versions(programs, package).1.is_some(),
                    Some(run) if run.code == WINGET_NO_APP_FOUND => false,
                    Some(run) => {
                        out.warn(&format!("winget list returned unexpected code {} for {package}; assuming current", run.code));
                        false
                    }
                    None => false,
                }
            }
            Self::Apt | Self::Pacman => {
                let (Some(installed), Some(available)) = (
                    self.installed_version(programs, package),
                    self.available_version(programs, package),
                ) else {
                    return false;
                };
                if self == Self::Apt {
                    programs
                        .capture(
                            "dpkg",
                            &["--compare-versions", &available, "gt", &installed],
                        )
                        .is_some_and(|run| run.code == 0)
                } else {
                    programs
                        .capture("vercmp", &[&available, &installed])
                        .is_some_and(|run| run.stdout.trim() == "1")
                }
            }
        }
    }

    pub fn install(self, programs: &Programs, package: &str, out: &Reporter) -> Result<()> {
        match self {
            Self::Winget => run_winget(programs, &["install", "--id", package], out),
            Self::Apt => run_root(programs, &["apt-get", "install", "-y", package], out),
            // --needed keeps an already-current package untouched.
            Self::Pacman => run_root(
                programs,
                &["pacman", "-S", "--needed", "--noconfirm", package],
                out,
            ),
        }
    }

    /// winget install that replaces the installer's default arguments, e.g. to pick the
    /// Visual Studio workloads. Other managers have no installer arguments to pass.
    pub fn install_with_override(
        self,
        programs: &Programs,
        package: &str,
        installer_args: &str,
        out: &Reporter,
    ) -> Result<()> {
        match self {
            Self::Winget => run_winget(
                programs,
                &["install", "--id", package, "--override", installer_args],
                out,
            ),
            Self::Apt | Self::Pacman => self.install(programs, package, out),
        }
    }

    pub fn upgrade(self, programs: &Programs, package: &str, out: &Reporter) -> Result<()> {
        match self {
            Self::Winget => run_winget(programs, &["upgrade", "--id", package], out),
            Self::Apt => run_root(
                programs,
                &["apt-get", "install", "-y", "--only-upgrade", package],
                out,
            ),
            Self::Pacman => bail!(
                "upgrading a single package is a partial upgrade, which Arch does not support"
            ),
        }
    }

    /// Refreshes the package lists (`apt-get update`); a no-op elsewhere.
    pub fn refresh(self, programs: &Programs, out: &Reporter) -> Result<()> {
        match self {
            Self::Apt => run_root(programs, &["apt-get", "update"], out),
            Self::Winget | Self::Pacman => Ok(()),
        }
    }

    /// Full system upgrade (`apt-get upgrade` / `pacman -Syu`).
    pub fn system_upgrade(self, programs: &Programs, out: &Reporter) -> Result<()> {
        match self {
            Self::Apt => {
                run_root(programs, &["apt-get", "update"], out)?;
                run_root(programs, &["apt-get", "upgrade", "-y"], out)
            }
            Self::Pacman => run_root(programs, &["pacman", "-Syu", "--noconfirm"], out),
            Self::Winget => bail!("not supported on Windows"),
        }
    }

    /// The command that brings system packages up to date, for advice in messages.
    pub fn upgrade_hint(self) -> &'static str {
        match self {
            Self::Winget => "winget upgrade --all",
            Self::Apt => "sudo apt-get update && sudo apt-get upgrade",
            Self::Pacman => "sudo pacman -Syu (or omarchy-update), or re-run with --system-upgrade",
        }
    }
}

fn winget_query<'a>(command: &'a str, package: &'a str) -> [&'a str; 6] {
    [
        command,
        "--id",
        package,
        "--exact",
        "--disable-interactivity",
        "--accept-source-agreements",
    ]
}

/// Best-effort parse of `winget list` for display: `(installed, available)`. Column
/// positions come from the header, because package names contain spaces.
fn winget_versions(programs: &Programs, package: &str) -> (Option<String>, Option<String>) {
    let Some(run) = winget_list(programs, package).filter(|run| run.code == 0) else {
        return (None, None);
    };
    let lines: Vec<String> = system::clean_lines(&run.stdout);
    let Some(header_index) = lines
        .iter()
        .position(|line| line.trim_start().starts_with("Name") && line.contains("Version"))
    else {
        return (None, None);
    };
    let (Some(header), Some(row)) = (lines.get(header_index), lines.get(header_index + 2)) else {
        return (None, None);
    };
    let column = |name: &str| header.find(name);
    let cell = |start: Option<usize>, end: Option<usize>| -> Option<String> {
        let start = start?;
        let chars: Vec<char> = row.chars().collect();
        let end = end.unwrap_or(chars.len()).min(chars.len());
        (start < end)
            .then(|| {
                chars[start..end]
                    .iter()
                    .collect::<String>()
                    .trim()
                    .to_string()
            })
            .filter(|text| !text.is_empty())
    };
    let (version, available, source) = (column("Version"), column("Available"), column("Source"));
    let version_end = [available, source]
        .into_iter()
        .flatten()
        .filter(|position| Some(*position) > version)
        .min();
    let available_end = source.filter(|position| Some(*position) > available);
    (
        cell(version, version_end),
        available.and_then(|_| cell(available, available_end)),
    )
}

/// `winget list` answers for one package, cached for the run: a single check otherwise asks
/// winget several times, and every call takes about a second. Installs clear the cache.
fn winget_list(programs: &Programs, package: &str) -> Option<CommandOutput> {
    let mut cache = WINGET_LIST_CACHE
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if let Some((_, run)) = cache.iter().find(|(id, _)| id == package) {
        return Some(run.clone());
    }
    let run = programs.capture("winget", &winget_query("list", package))?;
    cache.push((package.to_string(), run.clone()));
    Some(run)
}

fn forget_winget_list(package: &str) {
    WINGET_LIST_CACHE
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .retain(|(id, _)| id != package);
}

fn run_winget(programs: &Programs, args: &[&str], out: &Reporter) -> Result<()> {
    if let Some(package) = args.get(2) {
        forget_winget_list(package);
    }
    let mut full: Vec<&str> = args.to_vec();
    full.extend([
        "--exact",
        "--accept-package-agreements",
        "--accept-source-agreements",
        "--disable-interactivity",
    ]);
    let run = programs.run_logged(out, "winget", &full)?;
    if run.code == 0 {
        return Ok(());
    }
    // winget's own code for any installer failure says nothing; the installer's log does.
    let installer_log = system::clean_lines(&run.stdout).iter().find_map(|line| {
        line.trim()
            .strip_prefix("Installer log is available at:")
            .map(|path| path.trim().to_string())
    });
    match (run.code, installer_log) {
        (WINGET_INSTALLER_FAILED, Some(log)) => bail!("the installer failed (see {log})"),
        (WINGET_INSTALLER_FAILED, None) => bail!("the installer failed (winget code {})", run.code),
        (code, _) => bail!("winget exited with code {code}"),
    }
}

/// Runs a package-manager command as root, with the terminal attached so sudo can ask
/// for the password and the manager can show its progress.
fn run_root(programs: &Programs, args: &[&str], out: &Reporter) -> Result<()> {
    let (program, rest): (&str, Vec<&str>) = if programs.is_root() {
        (args[0], args[1..].to_vec())
    } else {
        ("sudo", args.to_vec())
    };
    out.info(&format!("{program} {}", rest.join(" ")));
    match programs.run_attached(program, &rest)? {
        CommandOutput { code: 0, .. } => Ok(()),
        CommandOutput { code, .. } => bail!("{} exited with code {code}", args[0]),
    }
}
