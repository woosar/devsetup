use anyhow::Result;

use crate::context::Context;
use crate::steps::Step;
use crate::steps::languages::node::mise::run_mise;
use crate::steps::languages::node::nvm_sh::run_nvm_sh;
use crate::steps::languages::node::nvm_windows::run_windows;
use crate::system::Platform;

/// Node through a version manager, then corepack with the newest pnpm on top.
///
/// - Windows: nvm-windows (winget). `nvm use` swaps a symlink under Program Files, which
///   needs elevation or Developer Mode; the step says so instead of failing cryptically.
/// - Linux with mise (Omarchy ships it): `mise use -g node@<version>`.
/// - Other Linux: nvm-sh in `~/.nvm`, installed and updated with its official script.
///
/// The target version comes from nodejs.org/dist/index.json, not from the managers'
/// human-oriented listings.
pub struct NodeStep;

impl Step for NodeStep {
    fn id(&self) -> &'static str {
        "node"
    }

    fn label(&self, ctx: &Context) -> String {
        let manager = if ctx.platform.is_windows() {
            "nvm-windows"
        } else if ctx.programs.find("mise").is_some() {
            "mise"
        } else {
            "nvm"
        };
        format!(
            "Node {} via {manager} (+ corepack, pnpm)",
            ctx.args.node_version
        )
    }

    fn supports(&self, _platform: &Platform) -> bool {
        true
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        if ctx.platform.is_windows() {
            run_windows(ctx)
        } else if ctx.programs.find("mise").is_some() {
            run_mise(ctx)
        } else {
            run_nvm_sh(ctx)
        }
    }
}
