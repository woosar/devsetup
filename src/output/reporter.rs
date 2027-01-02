use std::fs;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::Arc;

use crate::output::{Event, LineKind, Output, Record, Status};
use crate::step::Step;
use crate::system::{Environment, utc_timestamp};

/// What a run says and the per-tool result table. Every line also goes to the run log, so the
/// log is a full transcript of the run. The output decides whether lines are printed on the
/// console or sent to a screen.
#[derive(Debug)]
pub struct Reporter {
    output: Arc<Output>,
    color: bool,
    /// For the header of the run log.
    user: String,
    results: Vec<Record>,
}

const RULE_WIDTH: usize = 74;

impl Reporter {
    pub fn new(output: Arc<Output>, env: &Environment) -> Self {
        let color = std::io::stdout().is_terminal() && !env.refuses_color();
        Self {
            output,
            color,
            user: env.user_name().to_string(),
            results: Vec::new(),
        }
    }

    /// Creates `<dir>/devsetup_<timestamp>.log` and makes it the transcript of the run that
    /// `command` starts.
    pub fn start_log(&self, dir: PathBuf, mode: &str, platform: &str, command: &str) {
        let stamp = utc_timestamp("%Y-%m-%d_%H%M%S");
        let mut path = dir.join(format!("devsetup_{stamp}.log"));
        let mut suffix = 1;
        while path.exists() {
            path = dir.join(format!("devsetup_{stamp}-{suffix}.log"));
            suffix += 1;
        }
        let header = format!(
            "devsetup run {} UTC\nmode: {mode}\nplatform: {platform}\nuser: {}\ncommand: {command}\n\
             (times are UTC; lines starting with '$' are background queries, not shown on screen)\n",
            utc_timestamp("%Y-%m-%d %H:%M:%S"),
            self.user,
        );
        if let Err(err) = fs::create_dir_all(&dir)
            .map_err(anyhow::Error::from)
            .and_then(|()| self.output.start_log(&path, &header))
        {
            self.warn(&format!(
                "cannot write log '{}': {err:#}; continuing without a log",
                path.display()
            ));
        }
    }

    pub fn log_file(&self) -> Option<PathBuf> {
        self.output.log_path()
    }

    /// Prints a line, or hands `event` to the screen, and records the line in the log
    /// (without colour codes).
    fn emit(&self, event: Option<Event>, colored: &str, plain: &str) {
        for line in plain.lines() {
            self.output.log_line(line);
        }
        if plain.is_empty() {
            self.output.log_line("");
        }
        self.output.show(event, colored);
    }

    fn line(&self, kind: LineKind, text: &str, colored: &str, plain: &str) {
        self.emit(
            Some(Event::Line {
                kind,
                text: text.to_string(),
            }),
            colored,
            plain,
        );
    }

    pub fn plain(&self, text: &str) {
        self.emit(None, text, text);
    }

    pub fn banner(&self, text: &str) {
        let rule = "=".repeat(RULE_WIDTH);
        let title = format!("  {text}");
        self.emit(None, "", "");
        self.emit(None, &self.paint("36", &rule), &rule);
        self.emit(None, &self.paint("1;36", &title), &title);
        self.emit(None, &self.paint("36", &rule), &rule);
    }

    pub fn step(&self, id: Step, number: usize, total: usize, label: &str) {
        let rule = "-".repeat(RULE_WIDTH);
        let title = format!("  STEP {number}/{total}: {label}");
        let event = Event::Step {
            id,
            label: label.to_string(),
            total,
        };
        self.emit(None, "", "");
        self.emit(None, &self.paint("90", &rule), &rule);
        self.emit(Some(event), &self.paint("1", &title), &title);
        self.emit(None, &self.paint("90", &rule), &rule);
    }

    pub fn phase(&self, text: &str) {
        let line = format!("  > {text}");
        self.line(LineKind::Phase, text, &self.paint("90", &line), &line);
    }

    pub fn info(&self, text: &str) {
        let line = format!("    {text}");
        self.line(LineKind::Info, text, &line, &line);
    }

    pub fn ok(&self, text: &str) {
        self.tagged("32", "[ OK ]", LineKind::Ok, text);
    }

    pub fn act(&self, text: &str) {
        self.tagged("33", "[ >> ]", LineKind::Act, text);
    }

    pub fn warn(&self, text: &str) {
        self.tagged("33", "[WARN]", LineKind::Warn, text);
    }

    pub fn fail(&self, text: &str) {
        self.tagged("31", "[FAIL]", LineKind::Fail, text);
    }

    pub fn skip(&self, text: &str) {
        self.tagged("90", "[SKIP]", LineKind::Skip, text);
    }

    fn tagged(&self, code: &str, tag: &str, kind: LineKind, text: &str) {
        self.line(
            kind,
            text,
            &format!("    {} {text}", self.paint(code, tag)),
            &format!("    {tag} {text}"),
        );
    }

    /// Records a tool's outcome for the summary table.
    pub fn record(&mut self, tool: &str, status: Status, version: &str, detail: &str) {
        self.output.log_line(&format!(
            "    = {tool}: {}{}{}",
            status.label(),
            prefixed(" ", version),
            prefixed(" — ", detail)
        ));
        let record = Record::new(tool, status, version, detail);
        self.output.publish(Event::Record(record.clone()));
        self.results.push(record);
    }

    /// Prints the summary table and returns `(changed, failed)` counts.
    pub fn finish(&mut self) -> (usize, usize) {
        self.banner("Summary");
        let width = |pick: fn(&Record) -> &str, title: &str| {
            self.results
                .iter()
                .map(|row| pick(row).chars().count())
                .chain([title.len()])
                .max()
                .unwrap_or(0)
        };
        let tool_width = width(Record::tool, "Tool");
        let status_width = width(|row| row.status().label(), "Status");
        let version_width = width(Record::version, "Version");

        self.plain("");
        self.plain(&format!(
            "  {:tool_width$}  {:status_width$}  {:version_width$}  Notes",
            "Tool", "Status", "Version"
        ));
        self.plain(&format!(
            "  {}  {}  {}  -----",
            "-".repeat(tool_width),
            "-".repeat(status_width),
            "-".repeat(version_width)
        ));
        for row in &self.results {
            let status = format!("{:status_width$}", row.status().label());
            let colored = match row.status() {
                Status::Failed => self.paint("31", &status),
                Status::Installed | Status::Updated => self.paint("32", &status),
                Status::WouldInstall | Status::WouldUpdate => self.paint("33", &status),
                Status::UpToDate | Status::Skipped => status.clone(),
            };
            let line = |status: &str| {
                format!(
                    "  {:tool_width$}  {status}  {:version_width$}  {}",
                    row.tool(),
                    row.version(),
                    row.detail()
                )
            };
            self.emit(None, line(&colored).trim_end(), line(&status).trim_end());
        }

        let failed = self
            .results
            .iter()
            .filter(|row| row.status() == Status::Failed)
            .count();
        let changed = self
            .results
            .iter()
            .filter(|row| matches!(row.status(), Status::Installed | Status::Updated))
            .count();
        (changed, failed)
    }

    #[must_use]
    fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
}

#[must_use]
fn prefixed(prefix: &str, text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("{prefix}{text}")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::output::OutputTarget;
    use crate::system::scratch_dir;

    #[test]
    fn events_reach_the_channel_in_order() {
        let (events, received) = mpsc::channel();
        let mut out = Reporter::new(
            Arc::new(Output::new(OutputTarget::Channel(events))),
            &Environment::default(),
        );
        out.banner("not for the screen");
        out.step(Step::Git, 1, 1, "Git");
        out.ok("found");
        out.record("Git", Status::UpToDate, "2.51.0", "");
        drop(out);

        let seen: Vec<String> = received
            .into_iter()
            .map(|event| match event {
                Event::Step { id, .. } => format!("step {id}"),
                Event::Line { kind, text } => format!("{kind:?} {text}"),
                Event::Record(record) => format!("record {}", record.tool()),
            })
            .collect();
        assert_eq!(seen, ["step git", "Ok found", "record Git"]);
    }

    #[test]
    fn the_log_holds_the_lines_and_the_records() {
        let dir = scratch_dir("log-test").unwrap();
        // A channel nobody listens to keeps the test output clean and must not stop the log.
        let (events, _) = mpsc::channel();
        let mut out = Reporter::new(
            Arc::new(Output::new(OutputTarget::Channel(events))),
            &Environment::default(),
        );
        out.start_log(
            dir.path().to_path_buf(),
            "dry run",
            "Test",
            "devsetup --dry-run",
        );
        out.ok("found");
        out.record("Git", Status::UpToDate, "2.51.0", "");
        let log = fs::read_to_string(out.log_file().unwrap()).unwrap();

        assert!(log.contains("mode: dry run\nplatform: Test\n"));
        assert!(log.contains("command: devsetup --dry-run\n"));
        assert!(log.contains("    [ OK ] found\n"));
        assert!(log.ends_with("    = Git: UpToDate 2.51.0\n"));
    }
}
