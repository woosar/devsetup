/// Who looks after config files, shell rc files and the login shell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ConfigFiles {
    #[default]
    Managed,
    /// devsetup only installs tools.
    Untouched,
}
