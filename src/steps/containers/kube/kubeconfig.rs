use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result, bail};

use crate::context::Context;
use crate::options::OptionalPart;
use crate::output::Status;
use crate::system;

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

pub fn kubeconfig(ctx: &mut Context) -> Result<()> {
    let kube = ctx.platform.home().join(".kube");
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

    if !ctx.args.includes(OptionalPart::KubeScaffold) {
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
                .replace("{home}", &ctx.platform.home().display().to_string());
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
        if !ctx.args.forces_downloads() || existing == content {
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
