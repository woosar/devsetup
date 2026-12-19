use std::path::Path;

use anyhow::Result;

use crate::context::Context;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::system::{Version, install_root};

/// A tool that comes from the system package manager.
#[derive(Debug, Clone, Copy)]
pub struct SystemPackage<'a> {
    tool: &'a str,
    package: &'a str,
    program: &'a str,
    version_args: &'a [&'a str],
}

/// What can be done about an installed package.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PackageState {
    /// Installed by something else; a second copy would compete with it.
    Unmanaged,
    UpToDate,
    Outdated {
        latest: String,
        route: UpdateRoute,
    },
}

/// How an outdated package can be updated.
#[derive(Debug, Clone, PartialEq, Eq)]
enum UpdateRoute {
    Upgrade,
    /// Only together with the rest of the system.
    SystemUpgrade,
    /// These programs run from its folder, so they have to be closed first.
    Blocked(String),
}

impl UpdateRoute {
    /// `busy` lists the programs that run from the package's folder, if any.
    #[must_use]
    fn new(manager: PackageManager, busy: String) -> Self {
        match manager {
            PackageManager::Pacman => Self::SystemUpgrade,
            PackageManager::Winget | PackageManager::Apt if busy.is_empty() => Self::Upgrade,
            PackageManager::Winget | PackageManager::Apt => Self::Blocked(busy),
        }
    }
}

impl<'a> SystemPackage<'a> {
    #[must_use]
    pub fn new(
        tool: &'a str,
        package: &'a str,
        program: &'a str,
        version_args: &'a [&'a str],
    ) -> Self {
        Self {
            tool,
            package,
            program,
            version_args,
        }
    }

    /// Detects, installs or updates it.
    pub fn ensure(&self, ctx: &mut Context) -> Result<()> {
        let tool = self.tool;
        ctx.out
            .phase(&format!("A) Checking whether {tool} is installed"));
        let Some(location) = ctx.programs.find(self.program) else {
            return self.install(ctx);
        };
        let current = self
            .version(ctx)
            .map_or_else(|| "unknown".into(), |version| version.to_string());
        ctx.out
            .ok(&format!("{tool} {current} found at {}", location.display()));
        if ctx.args.skips_updates() {
            ctx.out.skip("Update check suppressed by --skip-updates.");
            ctx.out.record(tool, Status::Skipped, &current, "");
            return Ok(());
        }

        ctx.out
            .phase(&format!("B) Checking for a newer {tool} release"));
        match self.state(ctx, &location)? {
            PackageState::Unmanaged => {
                self.leave_alone(ctx, &current);
                Ok(())
            }
            PackageState::UpToDate => {
                ctx.out.ok(&format!("{tool} is up to date ({current})."));
                ctx.out.record(tool, Status::UpToDate, &current, "");
                Ok(())
            }
            PackageState::Outdated { latest, route } => {
                ctx.out
                    .info(&format!("Update available: {current} -> {latest}"));
                ctx.out.phase(&format!("C) Updating {tool}"));
                self.update(ctx, &current, &latest, &route)
            }
        }
    }

    fn version(&self, ctx: &Context) -> Option<Version> {
        ctx.programs.tool_version(self.program, self.version_args)
    }

    fn install(&self, ctx: &mut Context) -> Result<()> {
        let Self {
            tool,
            package,
            program,
            ..
        } = self;
        let manager = ctx.packages.manager().name();
        ctx.out.info(&format!("{program} was not found on PATH."));
        ctx.out
            .phase(&format!("B) Installing {tool} via {manager}"));
        if ctx.dry_run() {
            ctx.out
                .act(&format!("would install {package} via {manager}"));
            ctx.out.record(tool, Status::WouldInstall, "", "");
            return Ok(());
        }
        ctx.ensure_package_lists()?;
        ctx.packages.install(&ctx.programs, package, &ctx.out)?;
        ctx.programs.refresh_path(&ctx.platform);
        if ctx.programs.find(program).is_none() {
            ctx.out.warn(&format!(
                "{tool} installed, but not yet visible on PATH. Open a new terminal."
            ));
            ctx.out
                .record(tool, Status::Installed, "", "restart terminal for PATH");
            return Ok(());
        }
        let version = self.version(ctx);
        let version = version.as_ref().map_or("", Version::as_str);
        ctx.out.ok(&format!("{tool} {version} installed."));
        ctx.out.record(tool, Status::Installed, version, "");
        Ok(())
    }

    fn state(&self, ctx: &mut Context, location: &Path) -> Result<PackageState> {
        let manager = ctx.packages.manager();
        if !ctx.packages.is_installed(&ctx.programs, self.package) {
            return Ok(PackageState::Unmanaged);
        }
        if !ctx.dry_run() {
            ctx.ensure_package_lists()?;
        }
        if !ctx
            .packages
            .upgrade_available(&ctx.programs, self.package, &ctx.out)
        {
            return Ok(PackageState::UpToDate);
        }
        let latest = ctx
            .packages
            .available_version(&ctx.programs, self.package)
            .unwrap_or_else(|| "newer version".into());
        // Only winget's installers fail on running programs.
        let busy = match manager {
            PackageManager::Winget => install_root(location)
                .map(|root| ctx.programs.busy_programs(&root))
                .unwrap_or_default(),
            PackageManager::Apt | PackageManager::Pacman => String::new(),
        };
        let route = UpdateRoute::new(manager, busy);
        Ok(PackageState::Outdated { latest, route })
    }

    fn leave_alone(&self, ctx: &mut Context, current: &str) {
        let tool = self.tool;
        let manager = ctx.packages.manager().name();
        ctx.out.warn(&format!(
            "This {tool} was not installed by {manager} — leaving it alone to avoid a second copy."
        ));
        ctx.out.record(
            tool,
            Status::Skipped,
            current,
            &format!("not {manager}-managed"),
        );
    }

    fn update(
        &self,
        ctx: &mut Context,
        current: &str,
        latest: &str,
        route: &UpdateRoute,
    ) -> Result<()> {
        let tool = self.tool;
        match route {
            UpdateRoute::SystemUpgrade => {
                ctx.out
                    .warn("Arch does not support upgrading single packages (partial upgrade).");
                ctx.out.info(&format!(
                    "update the whole system instead: {}",
                    ctx.packages.manager().upgrade_hint()
                ));
                let detail = format!("-> {latest} via system upgrade");
                ctx.out.record(tool, Status::Skipped, current, &detail);
                Ok(())
            }
            UpdateRoute::Upgrade if ctx.dry_run() => {
                self.preview_upgrade(ctx, current, &format!("-> {latest}"));
                Ok(())
            }
            UpdateRoute::Blocked(busy) if ctx.dry_run() => {
                let detail = format!("-> {latest} (close first: {busy})");
                self.preview_upgrade(ctx, current, &detail);
                Ok(())
            }
            UpdateRoute::Blocked(busy) => {
                ctx.out.warn(&format!(
                    "{tool} is in use ({busy}); its installer cannot replace running files."
                ));
                ctx.out
                    .info("Close those windows/programs and re-run devsetup to update.");
                let detail = format!("-> {latest} blocked: in use by {busy}");
                ctx.out.record(tool, Status::Skipped, current, &detail);
                Ok(())
            }
            UpdateRoute::Upgrade => self.upgrade(ctx, current, latest),
        }
    }

    fn preview_upgrade(&self, ctx: &mut Context, current: &str, detail: &str) {
        ctx.out.act(&format!(
            "would upgrade {} via {}",
            self.package,
            ctx.packages.manager().name()
        ));
        ctx.out
            .record(self.tool, Status::WouldUpdate, current, detail);
    }

    fn upgrade(&self, ctx: &mut Context, current: &str, latest: &str) -> Result<()> {
        let tool = self.tool;
        ctx.packages
            .upgrade(&ctx.programs, self.package, &ctx.out)?;
        ctx.programs.refresh_path(&ctx.platform);
        let new = self
            .version(ctx)
            .map_or_else(|| latest.to_string(), |version| version.to_string());
        ctx.out.ok(&format!("{tool} updated: {current} -> {new}"));
        ctx.out
            .record(tool, Status::Updated, &new, &format!("was {current}"));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_programs_block_an_upgrade() {
        let route = |busy: &str| UpdateRoute::new(PackageManager::Winget, busy.into());
        assert_eq!(route(""), UpdateRoute::Upgrade);
        assert_eq!(
            route("bash.exe ×2"),
            UpdateRoute::Blocked("bash.exe ×2".into())
        );
    }

    #[test]
    fn arch_only_upgrades_the_whole_system() {
        assert_eq!(
            UpdateRoute::new(PackageManager::Pacman, String::new()),
            UpdateRoute::SystemUpgrade
        );
    }
}
