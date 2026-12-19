use std::sync::Arc;

use anyhow::{Result, bail};

use crate::context::Context;
use crate::data_structures::Step;
use crate::options::CliArgs;
use crate::output::{Output, OutputTarget, Reporter};
use crate::programs::Programs;
use crate::runner::refused::Refused;
use crate::runner::steps::all_steps;
use crate::system::Platform;

/// The platform, the options and every step this platform supports.
pub struct Prepared {
    pub ctx: Context,
    pub steps: Vec<Box<dyn Step>>,
}

/// The steps `args` select, in run order.
pub fn select<'a>(args: &CliArgs, steps: &'a [Box<dyn Step>]) -> Vec<&'a dyn Step> {
    steps
        .iter()
        .map(Box::as_ref)
        .filter(|step| step.wanted(args))
        .filter(|step| {
            args.selects(step.id())
                || (step.always_runs() && !args.skip.iter().any(|id| id == step.id()))
        })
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

    let steps: Vec<Box<dyn Step>> = all_steps()
        .into_iter()
        .filter(|step| step.supports(&platform))
        .collect();
    let known: Vec<&str> = steps.iter().map(|step| step.id()).collect();
    for id in args.only.iter().chain(&args.skip) {
        if !known.contains(&id.as_str()) {
            bail!(
                "unknown step '{id}' for this platform; available: {}",
                known.join(", ")
            );
        }
    }
    let offering: Vec<&str> = steps
        .iter()
        .filter(|step| step.offers_prerelease(&platform))
        .map(|step| step.id())
        .collect();
    for id in args.prerelease.iter().filter(|id| *id != "all") {
        if !offering.contains(&id.as_str()) {
            bail!(
                "step '{id}' has no prerelease track on this platform; available: {}",
                offering.join(", ")
            );
        }
    }
    Ok(Prepared {
        ctx: Context::new(args, platform, Reporter::new(output), programs),
        steps,
    })
}
