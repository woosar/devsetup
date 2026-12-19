use anyhow::{Result, anyhow};

use crate::context::Context;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::programs::{busy_programs, find_program, refresh_path, tool_version};
use crate::system::install_root;

impl Context {
    /// Detect / install / update a tool that comes from the system package manager.
    pub fn ensure_system_package(
        &mut self,
        tool: &str,
        package: &str,
        program: &str,
        version_args: &[&str],
    ) -> Result<()> {
        let manager = self
            .package_manager
            .ok_or_else(|| anyhow!("no package manager on this platform"))?;
        self.out
            .phase(&format!("A) Checking whether {tool} is installed"));
        let found = find_program(program);

        let Some(location) = found else {
            self.out.info(&format!("{program} was not found on PATH."));
            self.out
                .phase(&format!("B) Installing {tool} via {}", manager.name()));
            if self.dry_run() {
                self.out
                    .act(&format!("would install {package} via {}", manager.name()));
                self.out.record(tool, Status::WouldInstall, "", "");
                return Ok(());
            }
            self.ensure_package_lists()?;
            manager.install(package, &self.out)?;
            refresh_path(&self.platform);
            let version = tool_version(program, version_args).unwrap_or_default();
            if find_program(program).is_none() {
                self.out.warn(&format!(
                    "{tool} installed, but not yet visible on PATH. Open a new terminal."
                ));
                self.out
                    .record(tool, Status::Installed, "", "restart terminal for PATH");
            } else {
                self.out.ok(&format!("{tool} {version} installed."));
                self.out.record(tool, Status::Installed, &version, "");
            }
            return Ok(());
        };

        let current = tool_version(program, version_args).unwrap_or_else(|| "unknown".into());
        self.out
            .ok(&format!("{tool} {current} found at {}", location.display()));
        if self.args.skip_updates {
            self.out.skip("Update check suppressed by --skip-updates.");
            self.out.record(tool, Status::Skipped, &current, "");
            return Ok(());
        }

        self.out
            .phase(&format!("B) Checking for a newer {tool} release"));
        if !manager.is_installed(package) {
            self.out.warn(&format!(
                "This {tool} was not installed by {} — leaving it alone to avoid a second copy.",
                manager.name()
            ));
            self.out.record(
                tool,
                Status::Skipped,
                &current,
                &format!("not {}-managed", manager.name()),
            );
            return Ok(());
        }
        if manager != PackageManager::Winget && !self.dry_run() {
            self.ensure_package_lists()?;
        }
        if !manager.upgrade_available(package, &self.out) {
            self.out.ok(&format!("{tool} is up to date ({current})."));
            self.out.record(tool, Status::UpToDate, &current, "");
            return Ok(());
        }
        let latest = manager
            .available_version(package)
            .unwrap_or_else(|| "newer version".into());
        self.out
            .info(&format!("Update available: {current} -> {latest}"));

        self.out.phase(&format!("C) Updating {tool}"));
        if manager == PackageManager::Pacman {
            self.out
                .warn("Arch does not support upgrading single packages (partial upgrade).");
            self.out.info(&format!(
                "update the whole system instead: {}",
                manager.upgrade_hint()
            ));
            self.out.record(
                tool,
                Status::Skipped,
                &current,
                &format!("-> {latest} via system upgrade"),
            );
            return Ok(());
        }
        let busy = if manager == PackageManager::Winget {
            install_root(&location)
                .map(|root| busy_programs(&root))
                .unwrap_or_default()
        } else {
            String::new()
        };
        if self.dry_run() {
            self.out
                .act(&format!("would upgrade {package} via {}", manager.name()));
            let note = if busy.is_empty() {
                format!("-> {latest}")
            } else {
                format!("-> {latest} (close first: {busy})")
            };
            self.out.record(tool, Status::WouldUpdate, &current, &note);
            return Ok(());
        }
        if !busy.is_empty() {
            self.out.warn(&format!(
                "{tool} is in use ({busy}); its installer cannot replace running files."
            ));
            self.out
                .info("Close those windows/programs and re-run devsetup to update.");
            self.out.record(
                tool,
                Status::Skipped,
                &current,
                &format!("-> {latest} blocked: in use by {busy}"),
            );
            return Ok(());
        }
        manager.upgrade(package, &self.out)?;
        refresh_path(&self.platform);
        let new = tool_version(program, version_args).unwrap_or_else(|| latest.clone());
        self.out.ok(&format!("{tool} updated: {current} -> {new}"));
        self.out
            .record(tool, Status::Updated, &new, &format!("was {current}"));
        Ok(())
    }

    /// Installs the system libraries a toolchain needs at runtime but whose own installer does
    /// not provide (e.g. ICU for .NET, libatomic for Node), so minimal systems work too.
    pub fn ensure_prerequisites(
        &mut self,
        purpose: &str,
        apt: &[&str],
        pacman: &[&str],
    ) -> Result<()> {
        let Some(manager) = self.package_manager else {
            return Ok(());
        };
        let wanted = match manager {
            PackageManager::Apt => apt,
            PackageManager::Pacman => pacman,
            PackageManager::Winget => return Ok(()),
        };
        let missing: Vec<&str> = wanted
            .iter()
            .copied()
            .filter(|package| !manager.is_installed(package))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        self.out.info(&format!(
            "{purpose} needs system packages: {}",
            missing.join(" ")
        ));
        if self.dry_run() {
            self.out.act(&format!(
                "would install via {}: {}",
                manager.name(),
                missing.join(" ")
            ));
            return Ok(());
        }
        self.ensure_package_lists()?;
        for package in missing {
            manager.install(package, &self.out)?;
        }
        Ok(())
    }

    /// `apt-get update`, at most once per run.
    pub fn ensure_package_lists(&mut self) -> Result<()> {
        if self.apt_refreshed || self.package_manager != Some(PackageManager::Apt) {
            return Ok(());
        }
        if let Some(manager) = self.package_manager {
            manager.refresh(&self.out)?;
        }
        self.apt_refreshed = true;
        Ok(())
    }
}
