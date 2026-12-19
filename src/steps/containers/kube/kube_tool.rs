use anyhow::Result;

use crate::context::Context;
use crate::steps::containers::kube::tools::{fzf, helm, kubectl, kubectx};

/// A program that the step installs into `~/.local/bin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KubeTool {
    Kubectl,
    Kubectx,
    Fzf,
    Helm,
}

impl KubeTool {
    /// In install order.
    pub const ALL: [Self; 4] = [Self::Kubectl, Self::Kubectx, Self::Fzf, Self::Helm];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Kubectl => "kubectl",
            Self::Kubectx => "kubectx",
            Self::Fzf => "fzf",
            Self::Helm => "helm",
        }
    }

    pub fn install(self, ctx: &mut Context) -> Result<()> {
        match self {
            Self::Kubectl => kubectl(ctx),
            Self::Kubectx => kubectx(ctx),
            Self::Fzf => fzf(ctx),
            Self::Helm => helm(ctx),
        }
    }
}
