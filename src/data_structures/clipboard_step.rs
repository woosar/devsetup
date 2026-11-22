use anyhow::Result;

use crate::data_structures::{Context, Platform, Step};
use crate::helpers;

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
        helpers::ensure_system_package(ctx, "xclip", "xclip", "xclip", &["-version"])
    }
}
