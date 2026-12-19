use std::sync::Arc;

use anyhow::{Result, bail};

use crate::context::Context;
use crate::options::CliArgs;
use crate::output::{Output, OutputTarget, Reporter};
use crate::programs::Programs;
use crate::runner::refused::Refused;
use crate::step::Step;
use crate::system::Platform;

/// The platform, the options and every step this platform supports.
pub struct Prepared {
    pub ctx: Context,
    pub steps: Vec<Step>,
}

/// The steps `args` select, in run order.
pub fn select(args: &CliArgs, steps: &[Step]) -> Vec<Step> {
    steps
        .iter()
        .copied()
        .filter(|step| step.wanted(args))
        .filter(|step| args.selects(*step) || (step.always_runs() && !args.skip.contains(step)))
        .collect()
}

/// Checks that devsetup can run here and puts together what a run needs. Its output goes to
/// `target`.
pub fn prepare(args: CliArgs, target: OutputTarget) -> Result<Prepared> {
    let platform = Platform::detect().map_err(|err| Refused(format!("{err:#}")))?;
    let output = Arc::new(Output::new(target));
    let mut programs = Programs::new(Arc::clone(&output));
    if platform.is_linux() && programs.is_root() && std::env::var_os("SUDO_USER").is_some() {
        bail!(Refused(format!(
            "do not run devsetup with sudo.\nIt installs most tools into your home directory and calls sudo itself where root is needed.\nRun it again as your normal user: devsetup {}",
            std::env::args().skip(1).collect::<Vec<_>>().join(" ")
        )));
    }

    programs.set_env("COREPACK_ENABLE_DOWNLOAD_PROMPT", "0");
    programs.set_env("DOTNET_CLI_TELEMETRY_OPTOUT", "1");
    if platform.is_windows() {
        // wsl.exe writes UTF-16 unless told otherwise.
        programs.set_env("WSL_UTF8", "1");
    }
    programs.refresh_path(&platform);

    let steps: Vec<Step> = Step::ALL
        .into_iter()
        .filter(|step| step.supports(&platform))
        .collect();
    if let Some(step) = args
        .only
        .iter()
        .chain(&args.skip)
        .find(|step| !steps.contains(step))
    {
        bail!(
            "unknown step '{step}' for this platform; available: {}",
            Step::join_ids(&steps, ", ")
        );
    }
    let offering: Vec<Step> = steps
        .iter()
        .copied()
        .filter(|step| step.offers_prerelease(&platform))
        .collect();
    if let Some(step) = args
        .prerelease
        .named()
        .iter()
        .find(|step| !offering.contains(step))
    {
        bail!(
            "step '{step}' has no prerelease track on this platform; available: {}",
            Step::join_ids(&offering, ", ")
        );
    }
    Ok(Prepared {
        ctx: Context::new(args, platform, Reporter::new(output), programs),
        steps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selected(options: &[&str]) -> Vec<Step> {
        let options = options.iter().map(|option| option.to_string()).collect();
        let args = CliArgs::parse(options).unwrap().unwrap();
        select(&args, &Step::ALL)
    }

    #[test]
    fn the_shell_config_runs_unless_it_is_switched_off() {
        assert_eq!(selected(&["--only", "git"]), [Step::Git, Step::ShellEnv]);
        assert!(!selected(&["--skip", "shell-env"]).contains(&Step::ShellEnv));
        assert_eq!(selected(&["--only", "git", "--no-config"]), [Step::Git]);
    }

    #[test]
    fn the_system_upgrade_is_opt_in() {
        assert!(!selected(&[]).contains(&Step::SystemUpgrade));
        assert!(selected(&["--system-upgrade"]).contains(&Step::SystemUpgrade));
    }
}
