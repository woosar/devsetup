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
        ctx.phase(&format!("A) Checking whether {tool} is installed"));
        let Some(location) = ctx.find(self.program) else {
            return self.install(ctx);
        };
        let current = self
            .version(ctx)
            .map_or_else(|| "unknown".into(), |version| version.to_string());
        ctx.ok(&format!("{tool} {current} found at {}", location.display()));
        if ctx.args().skips_updates() {
            ctx.skip("Update check suppressed by --skip-updates.");
            ctx.record(tool, Status::Skipped, &current, "");
            return Ok(());
        }

        ctx.phase(&format!("B) Checking for a newer {tool} release"));
        match self.state(ctx, &location)? {
            PackageState::Unmanaged => {
                self.leave_alone(ctx, &current);
                Ok(())
            }
            PackageState::UpToDate => {
                ctx.ok(&format!("{tool} is up to date ({current})."));
                ctx.record(tool, Status::UpToDate, &current, "");
                Ok(())
            }
            PackageState::Outdated { latest, route } => {
                ctx.info(&format!("Update available: {current} -> {latest}"));
                ctx.phase(&format!("C) Updating {tool}"));
                self.update(ctx, &current, &latest, &route)
            }
        }
    }

    fn version(&self, ctx: &Context) -> Option<Version> {
        ctx.tool_version(self.program, self.version_args)
    }

    fn install(&self, ctx: &mut Context) -> Result<()> {
        let Self {
            tool,
            package,
            program,
            ..
        } = self;
        let manager = ctx.package_manager().name();
        ctx.info(&format!("{program} was not found on PATH."));
        ctx.phase(&format!("B) Installing {tool} via {manager}"));
        if ctx.dry_run() {
            ctx.act(&format!("would install {package} via {manager}"));
            ctx.record(tool, Status::WouldInstall, "", "");
            return Ok(());
        }
        ctx.ensure_package_lists()?;
        ctx.install_package(package)?;
        ctx.refresh_path();
        if ctx.find(program).is_none() {
            ctx.warn(&format!(
                "{tool} installed, but not yet visible on PATH. Open a new terminal."
            ));
            ctx.record(tool, Status::Installed, "", "restart terminal for PATH");
            return Ok(());
        }
        let version = self.version(ctx);
        let version = version.as_ref().map_or("", Version::as_str);
        ctx.ok(&format!("{tool} {version} installed."));
        ctx.record(tool, Status::Installed, version, "");
        Ok(())
    }

    fn state(&self, ctx: &mut Context, location: &Path) -> Result<PackageState> {
        let manager = ctx.package_manager();
        if !ctx.is_package_installed(self.package) {
            return Ok(PackageState::Unmanaged);
        }
        if !ctx.dry_run() {
            ctx.ensure_package_lists()?;
        }
        if !ctx.has_package_upgrade(self.package) {
            return Ok(PackageState::UpToDate);
        }
        let latest = ctx
            .available_package_version(self.package)
            .unwrap_or_else(|| "newer version".into());
        // Only winget's installers fail on running programs.
        let busy = match manager {
            PackageManager::Winget => install_root(location)
                .map(|root| ctx.busy_programs(&root))
                .unwrap_or_default(),
            PackageManager::Apt | PackageManager::Pacman => String::new(),
        };
        let route = UpdateRoute::new(manager, busy);
        Ok(PackageState::Outdated { latest, route })
    }

    fn leave_alone(&self, ctx: &mut Context, current: &str) {
        let tool = self.tool;
        let manager = ctx.package_manager().name();
        ctx.warn(&format!(
            "This {tool} was not installed by {manager} — leaving it alone to avoid a second copy."
        ));
        ctx.record(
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
                ctx.warn("Arch does not support upgrading single packages (partial upgrade).");
                ctx.info(&format!(
                    "update the whole system instead: {}",
                    ctx.package_manager().upgrade_hint()
                ));
                let detail = format!("-> {latest} via system upgrade");
                ctx.record(tool, Status::Skipped, current, &detail);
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
                ctx.warn(&format!(
                    "{tool} is in use ({busy}); its installer cannot replace running files."
                ));
                ctx.info("Close those windows/programs and re-run devsetup to update.");
                let detail = format!("-> {latest} blocked: in use by {busy}");
                ctx.record(tool, Status::Skipped, current, &detail);
                Ok(())
            }
            UpdateRoute::Upgrade => self.upgrade(ctx, current, latest),
        }
    }

    fn preview_upgrade(&self, ctx: &mut Context, current: &str, detail: &str) {
        ctx.act(&format!(
            "would upgrade {} via {}",
            self.package,
            ctx.package_manager().name()
        ));
        ctx.record(self.tool, Status::WouldUpdate, current, detail);
    }

    fn upgrade(&self, ctx: &mut Context, current: &str, latest: &str) -> Result<()> {
        let tool = self.tool;
        ctx.upgrade_package(self.package)?;
        ctx.refresh_path();
        let new = self
            .version(ctx)
            .map_or_else(|| latest.to_string(), |version| version.to_string());
        ctx.ok(&format!("{tool} updated: {current} -> {new}"));
        ctx.record(tool, Status::Updated, &new, &format!("was {current}"));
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
