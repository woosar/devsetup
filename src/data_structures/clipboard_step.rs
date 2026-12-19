use anyhow::Result;

use crate::context::Context;
use crate::data_structures::Step;
use crate::install;
use crate::system::Platform;

/// xclip, so piped output can go to the clipboard (`... | clip`, the alias lives in the
/// shell-env block).
pub struct ClipboardStep;

impl Step for ClipboardStep {
    fn id(&self) -> &'static str {
        "clipboard"
    }

    fn label(&self, _ctx: &Context) -> String {
        "xclip (clipboard from the shell)".into()
    }

    fn supports(&self, platform: &Platform) -> bool {
        platform.is_linux()
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        install::ensure_system_package(ctx, "xclip", "xclip", "xclip", &["-version"])
    }
}
