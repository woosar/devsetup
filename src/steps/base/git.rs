use anyhow::Result;

use crate::context::Context;
use crate::packages::PackageManager;

pub fn label(ctx: &Context) -> String {
    if ctx.platform.is_linux() {
        "Git (+ curl)".into()
    } else {
        "Git".into()
    }
}

pub fn run(ctx: &mut Context) -> Result<()> {
    if ctx.packages.manager() == PackageManager::Winget {
        return ctx.ensure_system_package("Git", "Git.Git", "git", &["--version"]);
    }
    ctx.ensure_system_package("Git", "git", "git", &["--version"])?;
    // The vendor installers (rustup, uv, .NET, nvm) download with curl.
    ctx.out.phase("curl (needed by the vendor installers)");
    ctx.ensure_system_package("curl", "curl", "curl", &["--version"])
}
