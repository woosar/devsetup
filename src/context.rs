//! What a step works with. Its methods are grouped by topic in the submodules, which is why
//! they are below this file: only there can they reach its private fields.

mod network;
mod output;
mod packages;
mod programs;

use std::path::Path;
use std::time::Duration;

use crate::options::CliArgs;
use crate::output::Reporter;
use crate::packages::{PackageManager, Packages};
use crate::programs::Programs;
use crate::system::{Environment, Platform};

/// Everything a step needs: the options, the platform, output, programs, and network access.
#[derive(Debug)]
pub struct Context {
    args: CliArgs,
    env: Environment,
    platform: Platform,
    out: Reporter,
    programs: Programs,
    packages: Packages,
    http: ureq::Agent,
    package_lists: PackageLists,
}

/// Whether `apt-get update` ran already, so that it happens at most once per run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PackageLists {
    Stale,
    Fresh,
}

impl Context {
    pub fn new(
        args: CliArgs,
        env: Environment,
        platform: Platform,
        out: Reporter,
        programs: Programs,
    ) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(600)))
            .user_agent(concat!("devsetup/", env!("CARGO_PKG_VERSION")))
            .build();
        let packages = Packages::new(PackageManager::for_platform(&platform));
        Self {
            args,
            env,
            platform,
            out,
            programs,
            packages,
            http: config.into(),
            package_lists: PackageLists::Stale,
        }
    }

    /// The options of this run. Like the environment and the platform, they never change.
    #[must_use]
    pub fn args(&self) -> &CliArgs {
        &self.args
    }

    #[must_use]
    pub fn env(&self) -> &Environment {
        &self.env
    }

    #[must_use]
    pub fn platform(&self) -> &Platform {
        &self.platform
    }

    #[must_use]
    pub fn dry_run(&self) -> bool {
        self.args.is_dry_run()
    }

    /// The user's home directory.
    #[must_use]
    pub fn home(&self) -> &Path {
        self.platform.home()
    }
}
