use std::path::Path;

use anyhow::{Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::programs::{CommandOutput, Programs};

impl Context {
    /// Clones a git repository, or fast-forwards an existing clone to its upstream.
    pub fn ensure_git_checkout(&mut self, tool: &str, url: &str, dir: &Path) -> Result<()> {
        let dir_text = dir.to_string_lossy().into_owned();
        if !dir.join(".git").exists() {
            if dir.exists() {
                self.out.warn(&format!(
                    "{} exists but is not a git checkout — leaving it alone",
                    dir.display()
                ));
                self.out
                    .record(tool, Status::Skipped, "", "not a git checkout");
                return Ok(());
            }
            if self.dry_run() {
                self.out
                    .act(&format!("would run: git clone --depth=1 {url} {dir_text}"));
                self.out.record(tool, Status::WouldInstall, "", "");
                return Ok(());
            }
            let run = self.programs.run_logged(
                &self.out,
                "git",
                &["clone", "--depth=1", url, &dir_text],
            )?;
            if !run.success() {
                bail!("git clone of {url} failed with exit code {}", run.code());
            }
            let head = git_head(&self.programs, dir);
            self.out
                .ok(&format!("{tool} cloned into {}", dir.display()));
            self.out.record(tool, Status::Installed, &head, "");
            return Ok(());
        }

        let head = git_head(&self.programs, dir);
        self.out
            .ok(&format!("{tool} found at {} ({head})", dir.display()));
        if self.args.skips_updates() {
            self.out.record(tool, Status::Skipped, &head, "");
            return Ok(());
        }
        let fetch = self
            .programs
            .capture("git", &["-C", &dir_text, "fetch", "--quiet"]);
        if !fetch.as_ref().is_some_and(CommandOutput::success) {
            self.out.warn("git fetch failed; cannot check for updates");
            self.out
                .record(tool, Status::Skipped, &head, "fetch failed");
            return Ok(());
        }
        let behind = self
            .programs
            .capture(
                "git",
                &["-C", &dir_text, "rev-list", "--count", "HEAD..@{u}"],
            )
            .and_then(|run| run.stdout().trim().parse::<u64>().ok())
            .unwrap_or(0);
        if behind == 0 {
            self.out.ok(&format!("{tool} is up to date ({head})."));
            self.out.record(tool, Status::UpToDate, &head, "");
            return Ok(());
        }
        self.out.info(&format!("{behind} new commit(s) upstream"));
        if self.dry_run() {
            self.out
                .act(&format!("would run: git -C {dir_text} pull --ff-only"));
            self.out.record(
                tool,
                Status::WouldUpdate,
                &head,
                &format!("{behind} commits behind"),
            );
            return Ok(());
        }
        let pull = self.programs.run_logged(
            &self.out,
            "git",
            &["-C", &dir_text, "pull", "--ff-only", "--quiet"],
        )?;
        if !pull.success() {
            self.out
                .warn("fast-forward failed (local changes in the checkout?); leaving it as is");
            self.out
                .record(tool, Status::Skipped, &head, "pull --ff-only failed");
            return Ok(());
        }
        let new = git_head(&self.programs, dir);
        self.out.ok(&format!("{tool} updated: {head} -> {new}"));
        self.out
            .record(tool, Status::Updated, &new, &format!("was {head}"));
        Ok(())
    }
}

fn git_head(programs: &Programs, dir: &Path) -> String {
    programs
        .capture(
            "git",
            &["-C", &dir.to_string_lossy(), "rev-parse", "--short", "HEAD"],
        )
        .map(|run| run.stdout().trim().to_string())
        .unwrap_or_default()
}
