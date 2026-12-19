use anyhow::Result;

use crate::context::Context;

pub fn label(_ctx: &Context) -> String {
    "xclip (clipboard from the shell)".into()
}

/// xclip, so piped output can go to the clipboard (`... | clip`, the alias lives in the
/// shell-env block).
pub fn run(ctx: &mut Context) -> Result<()> {
    ctx.ensure_system_package("xclip", "xclip", "xclip", &["-version"])
}
