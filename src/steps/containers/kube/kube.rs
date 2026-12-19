use anyhow::Result;

use crate::context::Context;
use crate::output::Status;
use crate::steps::Step;
use crate::steps::containers::kube::completions::completions;
use crate::steps::containers::kube::kubeconfig::kubeconfig;
use crate::steps::containers::kube::tools::{fzf, helm, kubectl, kubectx};
use crate::system::Platform;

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
