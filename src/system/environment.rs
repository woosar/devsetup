use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

/// The environment variables devsetup was started with, read once. Everything that needs one
/// gets this value, so a test can run with variables of its own.
///
/// Variables that installers change during a run are not in here: `Programs` re-reads those
/// from the registry.
#[derive(Clone, Default)]
pub struct Environment {
    variables: Arc<BTreeMap<String, OsString>>,
}

impl Environment {
    /// The environment of this process.
    pub fn read() -> Self {
        // A name that isn't Unicode is none that devsetup looks for.
        std::env::vars_os()
            .filter_map(|(name, value)| Some((name.into_string().ok()?, value)))
            .collect()
    }

    /// The value of any variable, e.g. for `%NAME%` in a Windows PATH.
    #[must_use]
    pub fn variable(&self, name: &str) -> Option<&OsStr> {
        self.variables.get(&key(name)).map(OsString::as_os_str)
    }

    fn text(&self, name: &str) -> Option<&str> {
        self.variable(name)?.to_str()
    }

    fn path(&self, name: &str) -> Option<PathBuf> {
        self.variable(name).map(PathBuf::from)
    }

    #[must_use]
    pub fn home(&self) -> Option<PathBuf> {
        self.path(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
    }

    /// devsetup's own state and generated shell files: `~/.config/devsetup` on every platform.
    #[must_use]
    pub fn state_dir(&self) -> Option<PathBuf> {
        Some(self.home()?.join(".config").join("devsetup"))
    }

    #[must_use]
    pub fn user_name(&self) -> &str {
        self.text("USERNAME")
            .or_else(|| self.text("USER"))
            .unwrap_or("unknown")
    }

    /// The PATH devsetup was started with.
    #[must_use]
    pub fn search_path(&self) -> Option<&OsStr> {
        self.variable("PATH")
    }

    /// Windows: the endings that make a file a program, such as `.exe`.
    #[must_use]
    pub fn program_extensions(&self) -> Vec<String> {
        self.text("PATHEXT")
            .unwrap_or(".COM;.EXE;.BAT;.CMD")
            .split(';')
            .filter(|extension| !extension.is_empty())
            .map(str::to_lowercase)
            .collect()
    }

    /// Windows: `AppData\Local`.
    #[must_use]
    pub fn local_app_data(&self) -> Option<PathBuf> {
        self.path("LOCALAPPDATA")
    }

    #[must_use]
    pub fn program_files(&self) -> Option<PathBuf> {
        self.path("ProgramFiles")
    }

    #[must_use]
    pub fn program_files_x86(&self) -> Option<PathBuf> {
        self.path("ProgramFiles(x86)")
    }

    #[must_use]
    pub fn windows_dir(&self) -> Option<PathBuf> {
        self.path("WINDIR")
    }

    /// Where nvm lives, if the user moved it.
    #[must_use]
    pub fn nvm_dir(&self) -> Option<PathBuf> {
        self.path("NVM_DIR")
    }

    /// Where oh-my-zsh lives, if the user moved it.
    #[must_use]
    pub fn oh_my_zsh_dir(&self) -> Option<PathBuf> {
        self.path("ZSH")
    }

    /// Where oh-my-zsh's plugins and themes live, if the user moved them.
    #[must_use]
    pub fn oh_my_zsh_custom_dir(&self) -> Option<PathBuf> {
        self.path("ZSH_CUSTOM")
    }

    /// The user's shell on Linux.
    #[must_use]
    pub fn shell(&self) -> Option<&OsStr> {
        self.variable("SHELL")
    }

    /// Linux: whether the desktop session runs on Wayland.
    #[must_use]
    pub fn is_wayland_session(&self) -> bool {
        self.variable("WAYLAND_DISPLAY")
            .is_some_and(|display| !display.is_empty())
    }

    /// Raises GitHub's limit for API calls.
    #[must_use]
    pub fn github_token(&self) -> Option<&str> {
        self.text("GITHUB_TOKEN")
    }

    /// Whether the user asked programs not to colour their output (<https://no-color.org>).
    #[must_use]
    pub fn refuses_color(&self) -> bool {
        self.variable("NO_COLOR").is_some()
    }

    #[must_use]
    pub fn is_started_by_sudo(&self) -> bool {
        self.variable("SUDO_USER").is_some()
    }
}

/// Windows ignores the case of variable names.
fn key(name: &str) -> String {
    if cfg!(windows) {
        name.to_uppercase()
    } else {
        name.to_string()
    }
}

/// Only the names: values can be secrets, such as `GITHUB_TOKEN`.
impl fmt::Debug for Environment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.variables.keys()).finish()
    }
}

impl<Name: AsRef<str>, Value: Into<OsString>> FromIterator<(Name, Value)> for Environment {
    fn from_iter<I: IntoIterator<Item = (Name, Value)>>(variables: I) -> Self {
        let variables = variables
            .into_iter()
            .map(|(name, value)| (key(name.as_ref()), value.into()))
            .collect();
        Self {
            variables: Arc::new(variables),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_hides_the_values() {
        let env = Environment::from_iter([("GITHUB_TOKEN", "secret")]);
        assert_eq!(env.github_token(), Some("secret"));
        let shown = format!("{env:?}");
        assert!(shown.contains("GITHUB_TOKEN") && !shown.contains("secret"));
    }

    #[test]
    fn names_ignore_case_only_on_windows() {
        let env = Environment::from_iter([("Path", "somewhere")]);
        assert_eq!(env.search_path().is_some(), cfg!(windows));
    }

    #[test]
    fn an_empty_wayland_display_is_no_wayland_session() {
        let session = |display: &str| {
            Environment::from_iter([("WAYLAND_DISPLAY", display)]).is_wayland_session()
        };
        assert!(session("wayland-1"));
        assert!(!session(""));
        assert!(!Environment::default().is_wayland_session());
    }

    #[test]
    fn missing_variables_have_fallbacks() {
        let env = Environment::default();
        assert_eq!(env.user_name(), "unknown");
        assert!(env.program_extensions().contains(&".exe".to_string()));
        assert_eq!(env.state_dir(), None);
    }
}
