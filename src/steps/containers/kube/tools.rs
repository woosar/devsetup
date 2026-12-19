use std::fs;
use std::path::PathBuf;

use anyhow::{Context as _, Result};

use crate::context::Context;
use crate::output::Status;
use crate::system;

fn local_bin(ctx: &Context) -> PathBuf {
    ctx.platform.home.join(".local/bin")
}

/// Decides whether `program` should be (re)installed into `~/.local/bin`. Records the
/// outcome and returns `None` when nothing is to be done.
fn plan(
    ctx: &mut Context,
    tool: &str,
    program: &str,
    current: Option<String>,
    latest: &str,
) -> Option<String> {
    let ours = local_bin(ctx).join(program);
    let found = ctx.programs.find(program);
    let current_text = current.clone().unwrap_or_default();
    if let Some(location) = &found {
        ctx.out.ok(&format!(
            "{tool} {} found at {}",
            if current_text.is_empty() {
                "?"
            } else {
                &current_text
            },
            location.display()
        ));
        if system::system_owned(location) {
            ctx.out
                .info("system package; the system upgrade keeps it current.");
            ctx.out
                .record(tool, Status::UpToDate, &current_text, "system package");
            return None;
        }
        if ctx.args.skip_updates {
            ctx.out.record(tool, Status::Skipped, &current_text, "");
            return None;
        }
        if *location == ours
            && current
                .as_deref()
                .is_some_and(|version| system::same_version(version, latest))
            && !ctx.args.force
        {
            ctx.out.ok(&format!("{tool} is up to date ({latest})."));
            ctx.out.record(tool, Status::UpToDate, &current_text, "");
            return None;
        }
    }
    ctx.out.info(&format!("target version: {latest}"));
    if ctx.dry_run() {
        ctx.out.act(&format!(
            "would install {tool} {latest} -> {}",
            ours.display()
        ));
        let status = if found.is_some() {
            Status::WouldUpdate
        } else {
            Status::WouldInstall
        };
        ctx.out
            .record(tool, status, &current_text, &format!("-> {latest}"));
        return None;
    }
    Some(current_text)
}

fn finish(ctx: &mut Context, tool: &str, before: &str, latest: &str) {
    ctx.programs.refresh_path(&ctx.platform);
    ctx.out.ok(&format!(
        "installed {tool} {latest} -> {}",
        local_bin(ctx).display()
    ));
    let status = if before.is_empty() {
        Status::Installed
    } else {
        Status::Updated
    };
    let detail = if before.is_empty() {
        String::new()
    } else {
        format!("was {before}")
    };
    ctx.out.record(tool, status, latest, &detail);
}

pub fn kubectl(ctx: &mut Context) -> Result<()> {
    let latest = ctx
        .http_text("https://dl.k8s.io/release/stable.txt")
        .context("could not reach dl.k8s.io")?
        .trim()
        .to_string();
    let current = ctx
        .programs
        .tool_version("kubectl", &["version", "--client"]);
    let Some(before) = plan(ctx, "kubectl", "kubectl", current, &latest) else {
        return Ok(());
    };
    let base = format!(
        "https://dl.k8s.io/release/{latest}/bin/linux/{}",
        ctx.platform.arch.go_name()
    );
    let dir = system::temp_dir("kubectl")?;
    let binary = dir.join("kubectl");
    let result = (|| -> Result<()> {
        ctx.download(&format!("{base}/kubectl"), &binary)?;
        let expected = ctx.http_text(&format!("{base}/kubectl.sha256"))?;
        system::verify_sha256(&binary, &expected)?;
        system::install_executable(&binary, &local_bin(ctx).join("kubectl"))
    })();
    let _ = fs::remove_dir_all(&dir);
    result?;
    finish(ctx, "kubectl", &before, &latest);
    Ok(())
}

pub fn kubectx(ctx: &mut Context) -> Result<()> {
    let tag = ctx.github_latest_tag("ahmetb/kubectx")?;
    let current = ctx.programs.tool_version("kubectx", &["--version"]);
    let Some(before) = plan(ctx, "kubectx", "kubectx", current, &tag) else {
        return Ok(());
    };
    let release = format!("https://github.com/ahmetb/kubectx/releases/download/{tag}");
    let dir = system::temp_dir("kubectx")?;
    let result = (|| -> Result<()> {
        let checksums = ctx.http_text(&format!("{release}/checksums.txt"))?;
        for program in ["kubectx", "kubens"] {
            let asset = format!(
                "{program}_{tag}_linux_{}.tar.gz",
                ctx.platform.arch.kubectx_name()
            );
            let archive = dir.join(&asset);
            ctx.download(&format!("{release}/{asset}"), &archive)?;
            let expected = system::checksum_from_list(&checksums, &asset)
                .with_context(|| format!("no checksum listed for {asset}"))?;
            system::verify_sha256(&archive, &expected)?;
            let binary = dir.join(program);
            system::extract_tar_gz_entry(&archive, program, &binary)?;
            system::install_executable(&binary, &local_bin(ctx).join(program))?;
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&dir);
    result?;
    finish(ctx, "kubectx + kubens", &before, &tag);
    Ok(())
}

pub fn fzf(ctx: &mut Context) -> Result<()> {
    // kubectx only needs *an* fzf; one from the distro or elsewhere is left alone.
    if let Some(location) = ctx.programs.find("fzf")
        && location != local_bin(ctx).join("fzf")
    {
        let version = ctx
            .programs
            .tool_version("fzf", &["--version"])
            .unwrap_or_default();
        ctx.out.ok(&format!(
            "fzf {version} already on PATH at {}; kubectx/kubens will use it",
            location.display()
        ));
        ctx.out
            .record("fzf", Status::UpToDate, &version, "existing install");
        return Ok(());
    }
    let tag = ctx.github_latest_tag("junegunn/fzf")?;
    let version = tag.trim_start_matches('v').to_string();
    let current = ctx.programs.tool_version("fzf", &["--version"]);
    let Some(before) = plan(ctx, "fzf", "fzf", current, &version) else {
        return Ok(());
    };
    let release = format!("https://github.com/junegunn/fzf/releases/download/{tag}");
    let asset = format!("fzf-{version}-linux_{}.tar.gz", ctx.platform.arch.go_name());
    let dir = system::temp_dir("fzf")?;
    let result = (|| -> Result<()> {
        let archive = dir.join(&asset);
        ctx.download(&format!("{release}/{asset}"), &archive)?;
        let checksums = ctx.http_text(&format!("{release}/fzf_{version}_checksums.txt"))?;
        let expected = system::checksum_from_list(&checksums, &asset)
            .with_context(|| format!("no checksum listed for {asset}"))?;
        system::verify_sha256(&archive, &expected)?;
        let binary = dir.join("fzf");
        system::extract_tar_gz_entry(&archive, "fzf", &binary)?;
        system::install_executable(&binary, &local_bin(ctx).join("fzf"))
    })();
    let _ = fs::remove_dir_all(&dir);
    result?;
    finish(ctx, "fzf", &before, &version);
    Ok(())
}

pub fn helm(ctx: &mut Context) -> Result<()> {
    let tag = ctx.github_latest_tag("helm/helm")?;
    let current = ctx
        .programs
        .capture("helm", &["version", "--template", "{{.Version}}"])
        .and_then(|run| system::first_version(&run.stdout));
    let Some(before) = plan(ctx, "helm", "helm", current, &tag) else {
        return Ok(());
    };
    let arch = ctx.platform.arch.go_name();
    let asset = format!("helm-{tag}-linux-{arch}.tar.gz");
    let dir = system::temp_dir("helm")?;
    let result = (|| -> Result<()> {
        let archive = dir.join(&asset);
        ctx.download(&format!("https://get.helm.sh/{asset}"), &archive)?;
        let checksum = ctx.http_text(&format!("https://get.helm.sh/{asset}.sha256sum"))?;
        let expected = checksum
            .split_whitespace()
            .next()
            .context("empty helm checksum file")?;
        system::verify_sha256(&archive, expected)?;
        let binary = dir.join("helm");
        system::extract_tar_gz_entry(&archive, &format!("linux-{arch}/helm"), &binary)?;
        system::install_executable(&binary, &local_bin(ctx).join("helm"))
    })();
    let _ = fs::remove_dir_all(&dir);
    result?;
    finish(ctx, "helm", &before, &tag);
    Ok(())
}
