use anyhow::Result;

use crate::context::Context;
use crate::packages::PackageManager;
use crate::steps::base::gh_stack;

pub fn label(_ctx: &Context) -> String {
    "GitHub CLI (gh) + gh-stack".into()
}

/// gh, for issues, pull requests and releases from the terminal, and its extension for stacked
/// pull requests. Logging in (`gh auth login`) is left to the user.
pub fn run(ctx: &mut Context) -> Result<()> {
    let package = match ctx.package_manager() {
        PackageManager::Winget => "GitHub.cli",
        PackageManager::Apt => "gh",
        PackageManager::Pacman => "github-cli",
    };
    ctx.ensure_system_package("GitHub CLI", package, "gh", &["--version"])?;
    gh_stack::run(ctx)
}
