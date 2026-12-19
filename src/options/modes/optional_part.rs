/// A part of a step that can be left out on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionalPart {
    /// The Aspire CLI and templates.
    Aspire,
    /// corepack and pnpm.
    Corepack,
    /// Making zsh the login shell.
    LoginShell,
    /// The two offline test contexts.
    KubeScaffold,
}
