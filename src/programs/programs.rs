use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use anyhow::{Context as _, Result};

use crate::output::{Output, Reporter};
use crate::programs::CommandOutput;
use crate::programs::registry::{RegistryScope, registry_env, registry_value};
use crate::programs::windowless::keep_windowless;
use crate::system::{Environment, Platform, Version};

/// Finds and runs programs, with the search path and the environment every one of them gets.
#[derive(Debug)]
pub struct Programs {
    /// Logs every command, and shows what the programs print.
    output: Arc<Output>,
    env: Environment,
    /// The PATH every child process gets and `find` searches. Kept here instead of in the
    /// process environment (`set_var` is unsafe) and refreshed after installs.
    search_path: Option<OsString>,
    /// Extra environment for every child process, e.g. `WSL_UTF8=1`.
    extra_env: Vec<(String, String)>,
}

impl Programs {
    /// No search path of its own yet: until `refresh_path` ran, the one of the process counts.
    pub fn new(output: Arc<Output>, env: Environment) -> Self {
        Self {
            output,
            env,
            search_path: None,
            extra_env: Vec::new(),
        }
    }

    /// Sets a variable for every program started from now on.
    pub fn set_env(&mut self, key: &str, value: &str) {
        self.extra_env.retain(|(existing, _)| existing != key);
        self.extra_env.push((key.to_string(), value.to_string()));
    }

    fn command(&self, program: &Path) -> Command {
        let mut command = self.interactive(program);
        keep_windowless(&mut command);
        command
    }

    /// A program that gets the terminal for itself, such as a shell. Unlike the ones devsetup
    /// runs, it may open a window on Windows.
    #[must_use]
    pub fn interactive(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        if let Some(path) = &self.search_path {
            command.env("PATH", path);
        }
        for (key, value) in &self.extra_env {
            command.env(key, value);
        }
        command
    }

    /// Runs a program to completion with its output captured. `None` if it cannot be started.
    pub fn capture(&self, program: &str, args: &[&str]) -> Option<CommandOutput> {
        self.capture_with_env(program, args, &[])
    }

    pub fn capture_with_env(
        &self,
        program: &str,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Option<CommandOutput> {
        let Some(resolved) = self.find(program) else {
            self.output
                .log_line(&format!("    $ {program} {} -> not found", args.join(" ")));
            return None;
        };
        let mut command = self.command(&resolved);
        command.args(args).stdin(Stdio::null());
        for (key, value) in env {
            command.env(key, value);
        }
        let output = command.output().ok()?;
        let code = output.status.code().unwrap_or(-1);
        self.output.log_line(&format!(
            "    $ {program} {} -> exit {code}",
            args.join(" ")
        ));
        Some(CommandOutput::new(
            code,
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    }

    /// Runs a program with stdin attached to the terminal (so sudo, chsh and installers can
    /// prompt), showing its output live and copying it into the run log. While a screen draws
    /// the output, the keyboard stays with the screen and the program gets no stdin.
    pub fn run_attached(&self, program: &str, args: &[&str]) -> Result<CommandOutput> {
        self.run_attached_with_env(program, args, &[])
    }

    pub fn run_attached_with_env(
        &self,
        program: &str,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Result<CommandOutput> {
        let stdin = if self.output.on_screen() {
            Stdio::null()
        } else {
            Stdio::inherit()
        };
        self.run_streamed(program, args, env, stdin)
    }

    /// Announces and runs a non-interactive program, showing its output live and copying it
    /// into the run log. The output is also returned for callers that inspect it.
    pub fn run_logged(
        &self,
        out: &Reporter,
        program: &str,
        args: &[&str],
    ) -> Result<CommandOutput> {
        out.info(&format!("{program} {}", args.join(" ")));
        self.run_streamed(program, args, &[], Stdio::null())
    }

    fn run_streamed(
        &self,
        program: &str,
        args: &[&str],
        env: &[(&str, &str)],
        stdin: Stdio,
    ) -> Result<CommandOutput> {
        let resolved = self
            .find(program)
            .with_context(|| format!("'{program}' was not found on PATH"))?;
        let mut command = self.command(&resolved);
        command
            .args(args)
            .stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in env {
            command.env(key, value);
        }
        self.output
            .log_line(&format!("    $ {program} {}", args.join(" ")));
        let mut child = command
            .spawn()
            .with_context(|| format!("'{program}' could not be started"))?;
        let stdout = child.stdout.take().context("child stdout missing")?;
        let stderr = child.stderr.take().context("child stderr missing")?;
        let output = Arc::clone(&self.output);
        let stdout_pump = std::thread::spawn(move || pump(stdout, io::stdout(), &output));
        let output = Arc::clone(&self.output);
        let stderr_pump = std::thread::spawn(move || pump(stderr, io::stderr(), &output));
        let status = child
            .wait()
            .with_context(|| format!("waiting for '{program}' failed"))?;
        let stdout = stdout_pump.join().unwrap_or_default();
        let stderr = stderr_pump.join().unwrap_or_default();
        let code = status.code().unwrap_or(-1);
        self.output
            .log_line(&format!("    $ {program} -> exit {code}"));
        Ok(CommandOutput::new(code, stdout, stderr))
    }

    /// Resolves a program name against the search PATH (and PATHEXT on Windows).
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        let candidate = Path::new(name);
        if candidate.components().count() > 1 {
            return candidate.is_file().then(|| candidate.to_path_buf());
        }
        let path = self.search_path.as_deref().or(self.env.search_path())?;
        let extensions: Vec<String> = if cfg!(windows) {
            self.env.program_extensions()
        } else {
            vec![String::new()]
        };
        for dir in std::env::split_paths(path) {
            for extension in &extensions {
                let file = dir.join(format!("{name}{extension}"));
                if file.is_file() {
                    return Some(file);
                }
            }
        }
        None
    }

    /// Rebuilds the search PATH after installs. On Windows the registry PATH (machine + user)
    /// is re-read, since installers only write it there; well-known user tool directories are
    /// added on every platform because first-time installers do not register them yet.
    pub fn refresh_path(&mut self, platform: &Platform) {
        let mut entries: Vec<PathBuf> = Vec::new();
        let home = platform.home();
        if platform.is_windows() {
            // nvm-windows registers %NVM_HOME%;%NVM_SYMLINK% unexpanded, so adopt those first.
            for name in ["NVM_HOME", "NVM_SYMLINK"] {
                if let Some(value) = registry_env(name) {
                    self.set_env(name, &value);
                }
            }
            for scope in [RegistryScope::Machine, RegistryScope::User] {
                if let Some(path) = registry_value(scope, "Path") {
                    entries.extend(std::env::split_paths(&self.expand_windows_vars(&path)));
                }
            }
            if entries.is_empty() {
                entries.extend(std::env::split_paths(
                    self.env.search_path().unwrap_or_default(),
                ));
            }
            let extra = [
                home.join(".cargo\\bin"),
                home.join(".local\\bin"),
                home.join(".dotnet\\tools"),
            ];
            entries.extend(extra);
            for name in ["NVM_HOME", "NVM_SYMLINK"] {
                if let Some(value) = self.extra_env(name) {
                    entries.push(PathBuf::from(value));
                }
            }
        } else {
            let first = [
                home.join(".local/bin"),
                home.join(".cargo/bin"),
                home.join(".dotnet"),
                home.join(".dotnet/tools"),
            ];
            entries.extend(first.into_iter().filter(|dir| dir.is_dir()));
            // WSL appends the Windows PATH (/mnt/c/...); its tools must never count as Linux installs.
            let inherited = std::env::split_paths(self.env.search_path().unwrap_or_default())
                .collect::<Vec<_>>();
            entries.extend(
                inherited
                    .into_iter()
                    .filter(|dir| !(platform.is_wsl() && dir.starts_with("/mnt/"))),
            );
        }

        let mut unique: Vec<PathBuf> = Vec::new();
        for entry in entries {
            if !entry.as_os_str().is_empty() && !unique.contains(&entry) {
                unique.push(entry);
            }
        }
        if let Ok(joined) = std::env::join_paths(unique) {
            self.search_path = Some(joined);
        }
    }

    fn extra_env(&self, name: &str) -> Option<String> {
        self.extra_env
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }

    /// A variable as the programs see it.
    fn variable(&self, name: &str) -> Option<String> {
        self.extra_env(name)
            .or_else(|| self.env.variable(name)?.to_str().map(str::to_string))
    }

    /// Expands `%NAME%` references against the extra environment, then the process environment.
    #[must_use]
    pub fn expand_windows_vars(&self, text: &str) -> OsString {
        let mut result = String::new();
        let mut rest = text;
        while let Some(start) = rest.find('%') {
            result.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            match after.find('%') {
                Some(end) => {
                    let name = &after[..end];
                    match self.variable(name) {
                        Some(value) => result.push_str(&value),
                        None => result.push_str(&format!("%{name}%")),
                    }
                    rest = &after[end + 1..];
                }
                None => {
                    result.push_str(&rest[start..]);
                    rest = "";
                }
            }
        }
        result.push_str(rest);
        OsString::from(result)
    }

    pub fn is_root(&self) -> bool {
        !cfg!(windows)
            && self
                .capture("id", &["-u"])
                .is_some_and(|run| run.stdout().trim() == "0")
    }

    /// Whether this Windows process runs elevated (`net session` needs admin rights).
    pub fn is_elevated(&self) -> bool {
        self.capture("net", &["session"])
            .is_some_and(|run| run.success())
    }

    /// Windows: the programs (other than devsetup) running from `dir` or below, as
    /// `bash.exe ×2, grep.exe`. Installers cannot replace a running exe, and winget reports that
    /// only as a generic "installer failed" (Git's even defaults its Retry/Cancel box to Cancel).
    /// Empty when nothing runs there or the process list cannot be read.
    pub fn busy_programs(&self, dir: &Path) -> String {
        if !cfg!(windows) {
            return String::new();
        }
        let prefix =
            format!("{}\\", dir.display().to_string().trim_end_matches('\\')).replace('\'', "''");
        let script = format!(
            "Get-CimInstance Win32_Process | Where-Object {{ $_.ExecutablePath -and $_.ExecutablePath.StartsWith('{prefix}', 'OrdinalIgnoreCase') }} | ForEach-Object {{ \"$($_.ProcessId) $($_.Name)\" }}"
        );
        let Some(run) = self
            .capture(
                "powershell",
                &["-NoProfile", "-NonInteractive", "-Command", &script],
            )
            .filter(|run| run.success())
        else {
            return String::new();
        };
        let own = std::process::id().to_string();
        let mut counts: Vec<(String, usize)> = Vec::new();
        for (pid, name) in run
            .stdout()
            .lines()
            .filter_map(|line| line.trim().split_once(' '))
        {
            if pid == own {
                continue;
            }
            match counts
                .iter_mut()
                .find(|(known, _)| known.eq_ignore_ascii_case(name))
            {
                Some((_, count)) => *count += 1,
                None => counts.push((name.to_string(), 1)),
            }
        }
        counts
            .iter()
            .map(|(name, count)| {
                if *count > 1 {
                    format!("{name} ×{count}")
                } else {
                    name.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Runs `program args` and returns the first version in its output.
    pub fn tool_version(&self, program: &str, args: &[&str]) -> Option<Version> {
        self.capture(program, args)
            .and_then(|run| Version::find_in(&run.combined()))
    }
}

/// Copies a child's output to the terminal as it arrives (raw, so prompts without a newline
/// show up at once), or to the screen line by line while one draws it, and writes it line
/// by line into the log. Returns everything read.
fn pump(mut source: impl Read, mut terminal: impl Write, output: &Output) -> String {
    let mut buffer = [0u8; 8192];
    let mut collected = Vec::new();
    let mut pending: Vec<u8> = Vec::new();
    loop {
        let read = match source.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        if !output.on_screen() {
            let _ = terminal.write_all(&buffer[..read]);
            let _ = terminal.flush();
        }
        collected.extend_from_slice(&buffer[..read]);
        pending.extend_from_slice(&buffer[..read]);
        while let Some(position) = pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = pending.drain(..=position).collect();
            output.program_line(&line);
        }
    }
    if !pending.is_empty() {
        output.program_line(&pending);
    }
    String::from_utf8_lossy(&collected).into_owned()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc;

    use super::*;
    use crate::output::{Event, OutputTarget};
    use crate::system::scratch_dir;

    #[test]
    fn finds_programs_only_in_its_own_search_path() {
        let dir = scratch_dir("find-test").unwrap();
        let file = dir.path().join(if cfg!(windows) {
            "devsetup-probe.exe"
        } else {
            "devsetup-probe"
        });
        fs::write(&file, "").unwrap();

        let output = Arc::new(Output::new(OutputTarget::Console));
        let mut programs = Programs::new(output, Environment::default());
        assert_eq!(programs.find("devsetup-probe"), None);
        programs.search_path = Some(dir.path().into());
        assert_eq!(programs.find("devsetup-probe"), Some(file));
    }

    #[test]
    fn program_output_reaches_the_screen_line_by_line() {
        let (events, received) = mpsc::channel();
        let output = Output::new(OutputTarget::Channel(events));
        let mut terminal = Vec::new();
        let collected = pump("first\n10%\r100%\nlast".as_bytes(), &mut terminal, &output);
        drop(output);

        let lines: Vec<String> = received
            .into_iter()
            .map(|event| match event {
                Event::Line { text, .. } => text,
                Event::Step { .. } | Event::Record(_) => panic!("only lines are expected"),
            })
            .collect();
        assert_eq!(lines, ["first", "100%", "last"]);
        assert_eq!(collected, "first\n10%\r100%\nlast");
        assert!(terminal.is_empty(), "the screen owns the terminal");
    }
}
