use anyhow::Result;

use crate::context::Context;

pub fn label(ctx: &Context) -> String {
    let tool = if uses_wl_clipboard(ctx) {
        "wl-clipboard"
    } else {
        "xclip"
    };
    format!("{tool} (clipboard from the shell)")
}

/// The clipboard tool of the session, so piped output can go to the clipboard (`... | clip`,
/// the alias lives in the shell-env block).
pub fn run(ctx: &mut Context) -> Result<()> {
    if uses_wl_clipboard(ctx) {
        ctx.ensure_system_package("wl-clipboard", "wl-clipboard", "wl-copy", &["--version"])
    } else {
        ctx.ensure_system_package("xclip", "xclip", "xclip", &["-version"])
    }
}

/// xclip only reaches the X11 clipboard. WSL can report a Wayland session too (WSLg), but
/// xclip works there.
fn uses_wl_clipboard(ctx: &Context) -> bool {
    ctx.env().is_wayland_session() && !ctx.platform().is_wsl()
}
