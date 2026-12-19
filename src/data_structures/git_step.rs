use anyhow::Result;

use crate::context::Context;
use crate::data_structures::Step;
use crate::install;
use crate::packages::PackageManager;
use crate::system::Platform;

pub struct GitStep;

impl Step for GitStep {
    fn id(&self) -> &'static str {
        "git"
    }

    fn label(&self, ctx: &Context) -> String {
        if ctx.platform.is_linux() {
            "Git (+ curl)".into()
        } else {
            "Git".into()
        }
    }

    fn supports(&self, _platform: &Platform) -> bool {
        true
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        if ctx.package_manager == Some(PackageManager::Winget) {
            return install::ensure_system_package(ctx, "Git", "Git.Git", "git", &["--version"]);
        }
        install::ensure_system_package(ctx, "Git", "git", "git", &["--version"])?;
        // The vendor installers (rustup, uv, .NET, nvm) download with curl.
        ctx.out.phase("curl (needed by the vendor installers)");
        install::ensure_system_package(ctx, "curl", "curl", "curl", &["--version"])
    }
}
