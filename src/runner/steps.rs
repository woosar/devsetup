use crate::data_structures::{
    BuildToolsStep, ClipboardStep, DotNetStep, GitStep, KubeStep, NodeStep, PodmanDesktopStep,
    PodmanStep, PromptStep, ProtobufStep, RustStep, ShellEnvStep, Step, SystemUpgradeStep,
    ThemeStep, UvStep, WslStep, ZshStep,
};

/// Every step in run order. Order matters: git before anything that clones, the C/C++
/// build tools before the toolchains that link through them, the prompt
/// before the theme that colours it, the shell config last.
pub fn all_steps() -> Vec<Box<dyn Step>> {
    vec![
        Box::new(SystemUpgradeStep),
        Box::new(GitStep),
        Box::new(BuildToolsStep),
        Box::new(ZshStep),
        Box::new(ClipboardStep),
        Box::new(UvStep),
        Box::new(RustStep),
        Box::new(DotNetStep),
        Box::new(ProtobufStep),
        Box::new(NodeStep),
        Box::new(WslStep),
        Box::new(PodmanStep),
        Box::new(PodmanDesktopStep),
        Box::new(KubeStep),
        Box::new(PromptStep),
        Box::new(ThemeStep),
        Box::new(ShellEnvStep),
    ]
}
