use std::fs;
use std::path::Path;

use anyhow::Result;

use crate::context::Context;

impl Context {
    /// Adds plugins to a single-line `plugins=(...)` in `.zshrc`. Multi-line or repeated
    /// definitions are too risky to rewrite blindly; those get a warning instead.
    pub fn add_omz_plugins(&self, zshrc: &Path, plugins: &[&str]) -> Result<()> {
        let Ok(text) = fs::read_to_string(zshrc) else {
            return Ok(());
        };
        let is_plugins_line = |line: &str| line.trim_start().starts_with("plugins=(");
        let plugin_lines: Vec<usize> = text
            .lines()
            .enumerate()
            .filter(|(_, line)| is_plugins_line(line))
            .map(|(index, _)| index)
            .collect();
        let [index] = plugin_lines[..] else {
            self.out.warn(&format!(
                "no single plugins=(...) line in {}; add by hand: {}",
                zshrc.display(),
                plugins.join(" ")
            ));
            return Ok(());
        };
        let line = text.lines().nth(index).unwrap_or_default();
        let Some(inner) = line
            .trim()
            .strip_prefix("plugins=(")
            .and_then(|rest| rest.strip_suffix(')'))
        else {
            self.out.warn(&format!(
                "plugins=(...) in {} spans several lines; add by hand: {}",
                zshrc.display(),
                plugins.join(" ")
            ));
            return Ok(());
        };
        let mut current: Vec<&str> = inner.split_whitespace().collect();
        let missing: Vec<&str> = plugins
            .iter()
            .copied()
            .filter(|plugin| !current.contains(plugin))
            .collect();
        if missing.is_empty() {
            self.out.ok(&format!(
                "oh-my-zsh plugins already enabled: {}",
                plugins.join(" ")
            ));
            return Ok(());
        }
        current.extend(&missing);
        let indent: String = line
            .chars()
            .take_while(|character| character.is_whitespace())
            .collect();
        let new_line = format!("{indent}plugins=({})", current.join(" "));
        let new_text: String = text
            .lines()
            .enumerate()
            .map(|(number, existing)| {
                if number == index {
                    new_line.clone()
                } else {
                    existing.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + if text.ends_with('\n') { "\n" } else { "" };
        self.write_if_changed(
            zshrc,
            &new_text,
            &format!("enable oh-my-zsh plugins: {}", missing.join(" ")),
        )?;
        Ok(())
    }
}
