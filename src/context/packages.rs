use anyhow::Result;

use crate::context::{Context, PackageLists};
use crate::packages::PackageManager;

/// The packages of the system's package manager.
impl Context {
    #[must_use]
    pub fn package_manager(&self) -> PackageManager {
        self.packages.manager()
    }

    pub fn is_package_installed(&mut self, package: &str) -> bool {
        self.packages.is_installed(&self.programs, package)
    }

    pub fn installed_package_version(&mut self, package: &str) -> Option<String> {
        self.packages.installed_version(&self.programs, package)
    }

    /// The newest version the package manager could install, if it reports one.
    pub fn available_package_version(&mut self, package: &str) -> Option<String> {
        self.packages.available_version(&self.programs, package)
    }

    pub fn has_package_upgrade(&mut self, package: &str) -> bool {
        self.packages
            .upgrade_available(&self.programs, package, &self.out)
    }

    pub fn install_package(&mut self, package: &str) -> Result<()> {
        self.packages.install(&self.programs, package, &self.out)
    }

    /// Installs a winget package with other arguments for its installer.
    pub fn install_package_with(&mut self, package: &str, installer_args: &str) -> Result<()> {
        self.packages
            .install_with_override(&self.programs, package, installer_args, &self.out)
    }

    pub fn upgrade_package(&mut self, package: &str) -> Result<()> {
        self.packages.upgrade(&self.programs, package, &self.out)
    }

    /// Upgrades every package of the system, which refreshes the package lists too.
    pub fn upgrade_system(&mut self) -> Result<()> {
        self.packages.system_upgrade(&self.programs, &self.out)?;
        self.package_lists = PackageLists::Fresh;
        Ok(())
    }

    /// `apt-get update`, at most once per run.
    pub fn ensure_package_lists(&mut self) -> Result<()> {
        if self.package_lists == PackageLists::Fresh
            || self.packages.manager() != PackageManager::Apt
        {
            return Ok(());
        }
        self.packages.refresh(&self.programs, &self.out)?;
        self.package_lists = PackageLists::Fresh;
        Ok(())
    }
}
