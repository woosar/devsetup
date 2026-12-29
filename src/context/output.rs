use std::path::PathBuf;

use crate::context::Context;
use crate::output::Status;
use crate::step::Step;

/// What a run says, and the records for its summary.
impl Context {
    /// A part of a step begins.
    pub fn phase(&self, text: &str) {
        self.out.phase(text);
    }

    pub fn info(&self, text: &str) {
        self.out.info(text);
    }

    pub fn ok(&self, text: &str) {
        self.out.ok(text);
    }

    /// What a dry run would do.
    pub fn act(&self, text: &str) {
        self.out.act(text);
    }

    pub fn skip(&self, text: &str) {
        self.out.skip(text);
    }

    pub fn warn(&self, text: &str) {
        self.out.warn(text);
    }

    pub fn fail(&self, text: &str) {
        self.out.fail(text);
    }

    /// A line without any mark.
    pub fn plain(&self, text: &str) {
        self.out.plain(text);
    }

    pub fn banner(&self, text: &str) {
        self.out.banner(text);
    }

    /// Announces step `number` of `total`.
    pub fn announce(&self, step: Step, number: usize, total: usize, label: &str) {
        self.out.step(step, number, total, label);
    }

    /// Records a tool's outcome for the summary table.
    pub fn record(&mut self, tool: &str, status: Status, version: &str, detail: &str) {
        self.out.record(tool, status, version, detail);
    }

    /// Prints the summary table and returns `(changed, failed)` counts.
    pub fn summarize(&mut self) -> (usize, usize) {
        self.out.finish()
    }

    /// Writes the transcript of this run into `dir` from now on.
    pub fn start_log(&self, dir: PathBuf, mode: &str) {
        self.out
            .start_log(dir, mode, &self.platform.describe(), &self.args.command());
    }

    #[must_use]
    pub fn log_file(&self) -> Option<PathBuf> {
        self.out.log_file()
    }
}
