use std::fs;
use std::io::IsTerminal;
use std::path::PathBuf;

use crate::data_structures::{Event, LineKind, Record};
use crate::helpers;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Installed,
    Updated,
    UpToDate,
    Skipped,
    WouldInstall,
    WouldUpdate,
    Failed,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Installed => "Installed",
            Status::Updated => "Updated",
            Status::UpToDate => "UpToDate",
            Status::Skipped => "Skipped",
            Status::WouldInstall => "WouldInstall",
            Status::WouldUpdate => "WouldUpdate",
            Status::Failed => "Failed",
        }
    }
}

/// Console output and the per-tool result table. Every line printed here also goes to the
/// run log (see `helpers::start_log`), so the log is a full transcript of the run. While a
/// screen has set an event sink (`helpers::set_sink`), lines go to it instead of the console.
pub struct Reporter {
    color: bool,
    results: Vec<Record>,
}

const RULE_WIDTH: usize = 74;

impl Reporter {
    pub fn new() -> Self {
        let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
        Self {
            color,
            results: Vec::new(),
        }
    }

    /// Creates `<dir>/devsetup_<timestamp>.log` and makes it the transcript of this run.
    pub fn start_log(&self, dir: PathBuf, mode: &str, platform: &str) {
        let stamp = helpers::utc_timestamp("%Y-%m-%d_%H%M%S");
        let mut path = dir.join(format!("devsetup_{stamp}.log"));
        let mut suffix = 1;
        while path.exists() {
            path = dir.join(format!("devsetup_{stamp}-{suffix}.log"));
            suffix += 1;
        }
        let header = format!(
            "devsetup run {} UTC\nmode: {mode}\nplatform: {platform}\nuser: {}\ncommand: {}\n\
             (times are UTC; lines starting with '$' are background queries, not shown on screen)\n",
            helpers::utc_timestamp("%Y-%m-%d %H:%M:%S"),
            helpers::user_name(),
            std::env::args().collect::<Vec<_>>().join(" "),
        );
        if let Err(err) = fs::create_dir_all(&dir)
            .map_err(anyhow::Error::from)
            .and_then(|()| helpers::start_log(&path, &header))
        {
            self.warn(&format!(
                "cannot write log '{}': {err:#}; continuing without a log",
                path.display()
            ));
        }
    }

    pub fn log_file(&self) -> Option<PathBuf> {
        helpers::log_path()
    }

    /// Prints a line, or hands `event` to the screen, and records the line in the log
    /// (without colour codes).
    fn emit(&self, event: Option<Event>, colored: &str, plain: &str) {
        for line in plain.lines() {
            helpers::log_line(line);
        }
        if plain.is_empty() {
            helpers::log_line("");
        }
        if !helpers::publishing() {
            println!("{colored}");
            return;
        }
        if let Some(event) = event {
            helpers::publish(event);
        }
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

    pub fn step(&self, id: &str, number: usize, total: usize, label: &str) {
        let rule = "-".repeat(RULE_WIDTH);
        let title = format!("  STEP {number}/{total}: {label}");
        let event = Event::Step {
            id: id.to_string(),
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
        helpers::log_line(&format!(
            "    = {tool}: {}{}{}",
            status.label(),
            prefixed(" ", version),
            prefixed(" — ", detail)
        ));
        let record = Record {
            tool: tool.into(),
            status,
            version: version.into(),
            detail: detail.into(),
        };
        if helpers::publishing() {
            helpers::publish(Event::Record(record.clone()));
        }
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
        let tool_width = width(|row| &row.tool, "Tool");
        let status_width = width(|row| row.status.label(), "Status");
        let version_width = width(|row| &row.version, "Version");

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
            let status = format!("{:status_width$}", row.status.label());
            let colored = match row.status {
                Status::Failed => self.paint("31", &status),
                Status::Installed | Status::Updated => self.paint("32", &status),
                Status::WouldInstall | Status::WouldUpdate => self.paint("33", &status),
                _ => status.clone(),
            };
            let line = |status: &str| {
                format!(
                    "  {:tool_width$}  {status}  {:version_width$}  {}",
                    row.tool, row.version, row.detail
                )
            };
            self.emit(None, line(&colored).trim_end(), line(&status).trim_end());
        }

        let failed = self
            .results
            .iter()
            .filter(|row| row.status == Status::Failed)
            .count();
        let changed = self
            .results
            .iter()
            .filter(|row| matches!(row.status, Status::Installed | Status::Updated))
            .count();
        (changed, failed)
    }

    fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
}

fn prefixed(prefix: &str, text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("{prefix}{text}")
    }
}
