use std::sync::Arc;

use anyhow::{Result, bail};

use crate::context::Context;
use crate::options::CliArgs;
use crate::output::{Output, OutputTarget, Reporter};
use crate::programs::Programs;
use crate::runner::refused::Refused;
use crate::step::Step;
use crate::system::{Environment, Platform};

/// The platform, the options and every step this platform supports.
#[derive(Debug)]
pub struct Prepared {
    ctx: Context,
    steps: Vec<Step>,
}

impl Prepared {
    /// Checks that devsetup can run here and puts together what a run needs. Its output goes to
    /// `target`.
    pub fn new(args: CliArgs, env: &Environment, target: OutputTarget) -> Result<Self> {
        let platform = Platform::detect(env).map_err(|err| Refused::new(format!("{err:#}")))?;
        let output = Arc::new(Output::new(target));
        let mut programs = Programs::new(Arc::clone(&output), env.clone());
        if platform.is_linux() && programs.is_root() && env.is_started_by_sudo() {
            bail!(Refused::new(format!(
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
            .selection()
            .named()
            .iter()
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
            .prerelease()
            .named()
            .iter()
            .find(|step| !offering.contains(step))
        {
            bail!(
                "step '{step}' has no prerelease track on this platform; available: {}",
                Step::join_ids(&offering, ", ")
            );
        }
        Ok(Self {
            ctx: Context::new(
                args,
                env.clone(),
                platform,
                Reporter::new(output, env),
                programs,
            ),
            steps,
        })
    }

    pub fn context(&self) -> &Context {
        &self.ctx
    }

    /// Every step this platform supports, in run order.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The steps the options select, in run order.
    pub fn selected(&self) -> Vec<Step> {
        select(self.ctx.args(), &self.steps)
    }

    /// The context, for the run to work with.
    pub fn into_context(self) -> Context {
        self.ctx
    }
}

/// The steps `args` select, in run order.
fn select(args: &CliArgs, steps: &[Step]) -> Vec<Step> {
    let selection = args.selection();
    steps
        .iter()
        .copied()
        .filter(|step| step.wanted(args))
        .filter(|step| {
            selection.selects(*step) || (step.always_runs() && !selection.rules_out(*step))
        })
        .collect()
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
