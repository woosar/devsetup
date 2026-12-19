use std::fs;

use anyhow::Result;

use crate::context::Context;

pub fn completions(ctx: &mut Context) -> Result<()> {
    let zsh_dir = ctx.platform.home().join(".local/share/zsh/completions");
    let bash_dir = ctx
        .platform
        .home()
        .join(".local/share/bash-completion/completions");
    let tag = ctx
        .programs
        .tool_version("kubectx", &["--version"])
        .map(|version| format!("v{version}"));
    let Some(tag) = tag else {
        ctx.out
            .info("kubectx not installed yet; completions follow on the next run.");
        return Ok(());
    };
    let base = format!("https://raw.githubusercontent.com/ahmetb/kubectx/{tag}/completion");
    let fetched = [
        (zsh_dir.join("_kubectx"), format!("{base}/_kubectx.zsh")),
        (zsh_dir.join("_kubens"), format!("{base}/_kubens.zsh")),
        (bash_dir.join("kubectx"), format!("{base}/kubectx.bash")),
        (bash_dir.join("kubens"), format!("{base}/kubens.bash")),
    ];
    let generated = [
        (bash_dir.join("kubectl"), "kubectl"),
        (bash_dir.join("helm"), "helm"),
    ];

    let mut written = Vec::new();
    for (path, url) in &fetched {
        if path.is_file() && !ctx.args.forces_downloads() {
            continue;
        }
        if !ctx.dry_run() {
            ctx.download(url, path)?;
        }
        written.push(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        );
    }
    for (path, program) in &generated {
        if (path.is_file() && !ctx.args.forces_downloads()) || ctx.programs.find(program).is_none()
        {
            continue;
        }
        if !ctx.dry_run() {
            let run = ctx
                .programs
                .capture(program, &["completion", "bash"])
                .filter(|run| run.success());
            let Some(run) = run else {
                ctx.out.warn(&format!("{program} completion bash failed"));
                continue;
            };
            fs::create_dir_all(&bash_dir)?;
            fs::write(path, run.stdout())?;
        }
        written.push(format!("{program} (bash)"));
    }
    if written.is_empty() {
        ctx.out.ok("completions present");
    } else if ctx.dry_run() {
        ctx.out
            .act(&format!("would write completions: {}", written.join(", ")));
    } else {
        ctx.out
            .ok(&format!("wrote completions: {}", written.join(", ")));
    }
    Ok(())
}
