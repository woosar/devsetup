use anyhow::Result;

use crate::context::Context;
use crate::install::system_package::SystemPackage;
use crate::packages::PackageManager;

impl Context {
    /// Detect / install / update a tool that comes from the system package manager.
    pub fn ensure_system_package(
        &mut self,
        tool: &str,
        package: &str,
        program: &str,
        version_args: &[&str],
    ) -> Result<()> {
        SystemPackage::new(tool, package, program, version_args).ensure(self)
    }

    /// Installs the system libraries a toolchain needs at runtime but whose own installer does
    /// not provide (e.g. ICU for .NET, libatomic for Node), so minimal systems work too.
    pub fn ensure_prerequisites(
        &mut self,
        purpose: &str,
        apt: &[&str],
        pacman: &[&str],
    ) -> Result<()> {
        let manager = self.packages.manager();
        let wanted = match manager {
            PackageManager::Apt => apt,
            PackageManager::Pacman => pacman,
            PackageManager::Winget => return Ok(()),
        };
        let missing: Vec<&str> = wanted
            .iter()
            .copied()
            .filter(|package| !self.packages.is_installed(&self.programs, package))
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
            self.packages.install(&self.programs, package, &self.out)?;
        }
        Ok(())
    }

    /// `apt-get update`, at most once per run.
    pub fn ensure_package_lists(&mut self) -> Result<()> {
        if self.apt_refreshed || self.packages.manager() != PackageManager::Apt {
            return Ok(());
        }
        self.packages.refresh(&self.programs, &self.out)?;
        self.apt_refreshed = true;
        Ok(())
    }
}
