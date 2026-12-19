use anyhow::Result;

use crate::context::Context;
use crate::options::Track;
use crate::steps::languages::dotnet::aspire::cli::aspire_cli;
use crate::steps::languages::dotnet::aspire::templates::aspire_templates;

pub fn aspire(ctx: &mut Context, track: Track) -> Result<()> {
    ctx.programs.refresh_path(&ctx.platform);
    if ctx.programs.find("dotnet").is_none() {
        ctx.out
            .warn("dotnet not available yet; skipping Aspire tooling. Re-run in a new terminal.");
        return Ok(());
    }
    ctx.out.phase("Aspire tooling (CLI + project templates)");
    warn_about_workload(ctx);
    aspire_cli(ctx, track)?;
    aspire_templates(ctx, track)
}

/// Aspire dropped the workload model in 9.0; a leftover workload causes confusing restore errors.
fn warn_about_workload(ctx: &Context) {
    let has_workload = ctx
        .programs
        .capture("dotnet", &["workload", "list"])
        .is_some_and(|run| {
            run.stdout()
                .lines()
                .any(|line| line.trim_start().starts_with("aspire "))
        });
    if has_workload {
        ctx.out.warn("A legacy \"aspire\" dotnet workload is installed; it has been obsolete since Aspire 9.0.");
        ctx.out
            .warn("Consider removing it: dotnet workload uninstall aspire");
    }
}
