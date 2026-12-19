use std::path::Path;

use anyhow::{Result, bail};

use crate::context::Context;
use crate::programs::{
    CommandOutput, RegistryScope, broadcast_environment_change, capture, expand_windows_vars,
    refresh_path, registry_value,
};

impl Context {
    /// Windows: makes `dir` part of the PATH every new terminal gets, by appending it to the
    /// user PATH in the registry when neither the machine nor the user PATH holds it yet. The
    /// value is written as REG_EXPAND_SZ so `%VAR%` entries keep working, and running programs
    /// (Explorer, so new terminals) are told the environment changed. Returns whether the user
    /// PATH changed (or would change on a dry run).
    pub fn ensure_user_path(&self, dir: &Path) -> Result<bool> {
        let comparable = |path: &Path| {
            path.to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_lowercase()
        };
        let wanted = comparable(dir);
        let persisted = [RegistryScope::Machine, RegistryScope::User]
            .into_iter()
            .filter_map(|scope| registry_value(scope, "Path"))
            .any(|path| {
                std::env::split_paths(&expand_windows_vars(&path))
                    .any(|entry| comparable(&entry) == wanted)
            });
        if persisted {
            return Ok(false);
        }
        if self.dry_run() {
            self.out
                .act(&format!("would add {} to the user PATH", dir.display()));
            return Ok(true);
        }
        let current = registry_value(RegistryScope::User, "Path").unwrap_or_default();
        let current = current.trim().trim_end_matches(';');
        let dir_text = dir.display().to_string();
        let updated = if current.is_empty() {
            dir_text
        } else {
            format!("{current};{dir_text}")
        };
        let run = capture(
            "reg",
            &[
                "add",
                r"HKCU\Environment",
                "/v",
                "Path",
                "/t",
                "REG_EXPAND_SZ",
                "/d",
                &updated,
                "/f",
            ],
        );
        if !run.as_ref().is_some_and(CommandOutput::success) {
            bail!(
                "could not write the user PATH: {}",
                run.map(|run| run.stderr.trim().to_string())
                    .unwrap_or_default()
            );
        }
        broadcast_environment_change();
        refresh_path(&self.platform);
        self.out.ok(&format!(
            "added {} to the user PATH (new terminals pick it up)",
            dir.display()
        ));
        Ok(true)
    }
}
