use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};

use crate::context::Context;
use crate::data_structures::Step;
use crate::output::Status;
use crate::system::{self, Platform};

const TEMPLATE_MARKER: &str = "Template for one machine";
const SCAFFOLD_MARKER: &str = "scaffold-placeholder-not-a-real-credential";

const EXAMPLE_TEMPLATE: &str = r#"# Template for one machine / cluster.
# Copy to a real name ending in .yaml, e.g. ~/.kube/config.d/work-prod.yaml
# then: chmod 600 ~/.kube/config.d/work-prod.yaml
#
# Rules for files in this directory:
#  1. cluster/user/context names must be unique across ALL files here --
#     on a collision the FIRST file in $KUBECONFIG wins, silently.
#  2. no `current-context:` key -- that lives only in ~/.kube/config.
#  3. chmod 600, these usually hold credentials.
apiVersion: v1
kind: Config

clusters:
  - name: work-prod
    cluster:
      server: https://k8s-prod.example.com:6443
      certificate-authority: /path/to/ca.crt
      # or inline: certificate-authority-data: LS0tLS1CRUdJTi...

users:
  - name: work-prod-admin
    user:
      # pick ONE auth style:
      client-certificate: /path/to/client.crt
      client-key: /path/to/client.key
      # token: <bearer-token>
      # exec:
      #   apiVersion: client.authentication.k8s.io/v1
      #   command: aws
      #   args: [eks, get-token, --cluster-name, work-prod]

contexts:
  - name: work-prod
    context:
      cluster: work-prod
      user: work-prod-admin
      namespace: default
"#;

const SCAFFOLD_TEMPLATE: &str = r#"# ===========================================================================
# Scaffold context: {name}
# ===========================================================================
# Right now there is NO cluster behind this. It is a working, switchable
# context so 'kubectx' can be exercised offline -- switching is a purely local
# kubeconfig edit, so it works fine. Anything that talks to the API server
# (kubectl get pods, kubens) will fail against it. That is expected.
#
# ---------------------------------------------------------------------------
# TO TURN THIS INTO A REAL MACHINE: fill in the four <ANGLE-BRACKET> values
# below, pick one auth style, then rename:
#
#   1. rename the file:        mv {file} ~/.kube/config.d/<machine>.yaml
#   2. replace every "{name}" below with <machine>  (3 places: cluster,
#      user, context -- they must be unique across ALL files in config.d)
#   3. kubeconfig_rebuild && kubectx        # picks it up immediately
#
# No 'current-context:' key belongs in this file -- that lives only in
# ~/.kube/config, which is the single write target for kubectx/kubens.
# ---------------------------------------------------------------------------
apiVersion: v1
kind: Config

clusters:
  - name: {name}
    cluster:
      # <API-SERVER> e.g. https://k8s.corp.example.com:6443
      server: https://{host}:6443
      # <CA> how to trust the cluster's certificate -- pick one:
      #   certificate-authority: {home}/.kube/config.d/{name}-ca.crt
      #   certificate-authority-data: <base64 of the CA PEM>
      # only while testing against a throwaway cluster:
      #   insecure-skip-tls-verify: true

users:
  - name: {name}
    user:
      # <CREDENTIAL> pick ONE of the following and delete the rest.
      #
      # 1) bearer token (service account, kubeadm token)
      token: scaffold-placeholder-not-a-real-credential
      #
      # 2) client certificate
      #   client-certificate: {home}/.kube/config.d/{name}-client.crt
      #   client-key: {home}/.kube/config.d/{name}-client.key
      #
      # 3) exec plugin (EKS / GKE / AKS / OIDC)
      #   exec:
      #     apiVersion: client.authentication.k8s.io/v1
      #     command: aws
      #     args: [eks, get-token, --cluster-name, {name}]
      #
      # 4) username + password (basic auth, rare and deprecated)
      #   username: <user>
      #   password: <password>

contexts:
  - name: {name}
    context:
      cluster: {name}
      user: {name}
      # <NAMESPACE> the default namespace for this context
      namespace: {namespace}
"#;

/// kubectl, kubectx/kubens, fzf and helm in `~/.local/bin` (newest upstream releases, sha256
/// verified), shell completions, the split kubeconfig layout (`~/.kube/config` as the write
/// target plus one file per cluster in `~/.kube/config.d`) and two offline test contexts.
/// The shell wiring (`kubeconfig_rebuild`, aliases) is written by the shell-config step.
pub struct KubeStep;

impl Step for KubeStep {
    fn id(&self) -> &'static str {
        "kube"
    }

    fn label(&self, _ctx: &Context) -> String {
        "kubectl + kubectx/kubens + fzf + helm, split kubeconfig".into()
    }

    fn supports(&self, platform: &Platform) -> bool {
        platform.is_linux()
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        // Each binary is independent: one failing download must not stop the others.
        let installs: [(&str, Installer); 4] = [
            ("kubectl", kubectl),
            ("kubectx", kubectx),
            ("fzf", fzf),
            ("helm", helm),
        ];
        for (tool, install) in installs {
            ctx.out.phase(tool);
            if let Err(err) = install(ctx) {
                ctx.out.fail(&format!("{err:#}"));
                ctx.out
                    .record(tool, Status::Failed, "", &format!("{err:#}"));
            }
        }
        ctx.out.phase("shell completions");
        completions(ctx)?;
        ctx.out.phase("split kubeconfig (~/.kube/config.d)");
        if ctx.skip_config("kubeconfig", "~/.kube layout") {
            return Ok(());
        }
        kubeconfig(ctx)?;

        let zshrc = ctx.platform.home.join(".zshrc");
        if zshrc.is_file() && ctx.platform.home.join(".oh-my-zsh").is_dir() {
            ctx.out.phase("oh-my-zsh plugins (kubectl, helm)");
            ctx.add_omz_plugins(&zshrc, &["kubectl", "helm"])?;
        }
        Ok(())
    }
}

type Installer = fn(&mut Context) -> Result<()>;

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

fn kubectl(ctx: &mut Context) -> Result<()> {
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

fn kubectx(ctx: &mut Context) -> Result<()> {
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

fn fzf(ctx: &mut Context) -> Result<()> {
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

fn helm(ctx: &mut Context) -> Result<()> {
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

fn completions(ctx: &mut Context) -> Result<()> {
    let zsh_dir = ctx.platform.home.join(".local/share/zsh/completions");
    let bash_dir = ctx
        .platform
        .home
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
        if path.is_file() && !ctx.args.force {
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
        if (path.is_file() && !ctx.args.force) || ctx.programs.find(program).is_none() {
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
            fs::write(path, run.stdout)?;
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

fn kubeconfig(ctx: &mut Context) -> Result<()> {
    let kube = ctx.platform.home.join(".kube");
    let config_d = kube.join("config.d");
    let config = kube.join("config");
    let mut created = Vec::new();

    if ctx.dry_run() {
        if !config_d.is_dir() {
            ctx.out
                .act(&format!("would create {} (mode 700)", config_d.display()));
        }
        if !config.is_file() {
            ctx.out
                .act(&format!("would create an empty {}", config.display()));
        }
    } else {
        fs::create_dir_all(&config_d)
            .with_context(|| format!("cannot create {}", config_d.display()))?;
        system::set_mode(&config_d, 0o700)?;
        // The base config is the write target for current-context; it must exist.
        if !config.is_file() {
            fs::write(
                &config,
                "apiVersion: v1\nkind: Config\nclusters: []\nusers: []\ncontexts: []\n",
            )?;
            system::set_mode(&config, 0o600)?;
            created.push("config".to_string());
        }
    }

    // .template keeps it out of the *.yaml glob that builds KUBECONFIG.
    let template = config_d.join("EXAMPLE.yaml.template");
    if write_generated(ctx, &template, EXAMPLE_TEMPLATE, TEMPLATE_MARKER)? {
        created.push("EXAMPLE.yaml.template".into());
    }

    if ctx.args.no_kube_scaffold {
        ctx.out
            .skip("scaffold contexts skipped by --no-kube-scaffold");
    } else {
        // .invalid is a reserved TLD (RFC 2606): guaranteed never to resolve.
        for (name, host, namespace) in [
            ("scaffold-alpha", "alpha.scaffold.invalid", "alpha-ns"),
            ("scaffold-beta", "beta.scaffold.invalid", "beta-ns"),
        ] {
            let file = config_d.join(format!("{name}.yaml"));
            let content = SCAFFOLD_TEMPLATE
                .replace("{name}", name)
                .replace("{host}", host)
                .replace("{namespace}", namespace)
                .replace("{file}", &file.display().to_string())
                .replace("{home}", &ctx.platform.home.display().to_string());
            if write_generated(ctx, &file, &content, SCAFFOLD_MARKER)? {
                created.push(format!("{name}.yaml"));
            }
        }
    }

    if created.is_empty() {
        ctx.out.ok("kubeconfig layout in place");
        ctx.out.record(
            "kubeconfig",
            Status::UpToDate,
            "",
            &config_d.display().to_string(),
        );
    } else {
        let status = if ctx.dry_run() {
            Status::WouldInstall
        } else {
            Status::Installed
        };
        ctx.out.ok(&format!("kubeconfig: {}", created.join(", ")));
        ctx.out
            .record("kubeconfig", status, "", &created.join(", "));
    }
    Ok(())
}

/// Writes a generated file when missing, or with `--force` while it is still pristine
/// (still carries `marker`). A file the user filled in is theirs and never touched.
fn write_generated(ctx: &Context, path: &Path, content: &str, marker: &str) -> Result<bool> {
    if let Ok(existing) = fs::read_to_string(path) {
        if !existing.contains(marker) {
            ctx.out.ok(&format!(
                "{} has been filled in — leaving it untouched",
                path.display()
            ));
            return Ok(false);
        }
        if !ctx.args.force || existing == content {
            return Ok(false);
        }
    }
    if ctx.dry_run() {
        ctx.out.act(&format!("would write {}", path.display()));
        return Ok(true);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content).with_context(|| format!("cannot write {}", path.display()))?;
    system::set_mode(path, 0o600)?;
    if !path.is_file() {
        bail!("{} was not written", path.display());
    }
    Ok(true)
}
