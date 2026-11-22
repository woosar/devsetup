use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, anyhow, bail};
use sha2::{Digest, Sha256};

use crate::data_structures::{
    BuildToolsStep, CliArgs, ClipboardStep, CommandOutput, Context, DotNetStep, Event, GitStep,
    KubeStep, LineKind, Listing, NodeStep, Outcome, Platform, PodmanDesktopStep, PodmanStep,
    PromptStep, ProtobufStep, Reporter, RustStep, ShellEnvStep, Status, Step, StepInfo,
    SystemUpgradeStep, ThemeStep, UvStep, WslStep, ZshStep,
};

/// The PATH every child process gets and `find_program` searches. Kept here instead of in
/// the process environment (`set_var` is unsafe) and refreshed after installs.
static SEARCH_PATH: Mutex<Option<OsString>> = Mutex::new(None);

/// Extra environment for every child process, e.g. `WSL_UTF8=1`.
static EXTRA_ENV: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// The run log: a full transcript of the screen plus every command the run executed.
static LOG: Mutex<Option<(PathBuf, File)>> = Mutex::new(None);

/// Why a run cannot start on this machine; the command line exits with code 2 for it.
#[derive(Debug)]
struct Refused(String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// The command-line entry: parses `args`, then lists or runs the steps on the console.
pub fn run(args: Vec<String>) -> Result<i32> {
    let Some(args) = CliArgs::parse(args)? else {
        println!("{}", CliArgs::usage());
        return Ok(0);
    };
    let result = if args.list {
        listing(args).map(print_listing)
    } else {
        execute(args).map(print_log_path)
    };
    match result {
        Err(err) if err.downcast_ref::<Refused>().is_some() => {
            eprintln!("error: {err:#}");
            Ok(2)
        }
        result => result,
    }
}

fn print_listing(listing: Listing) -> i32 {
    println!("steps on {}:", listing.platform);
    for step in &listing.steps {
        let marker = if step.runs { "*" } else { " " };
        let track = if step.offers_prerelease { "[pre]" } else { "" };
        println!("  {marker} {:16} {track:5} {}", step.id, step.label);
    }
    println!("\n(* = runs with the current options, [pre] = offers --prerelease)");
    0
}

fn print_log_path(outcome: Outcome) -> i32 {
    if let Some(log) = &outcome.log {
        println!("  Full log: {}", log.display());
    }
    outcome.code
}

/// The platform, the options and every step this platform supports.
struct Prepared {
    ctx: Context,
    steps: Vec<Box<dyn Step>>,
}

/// The steps `args` select, in run order.
fn select<'a>(args: &CliArgs, steps: &'a [Box<dyn Step>]) -> Vec<&'a dyn Step> {
    steps
        .iter()
        .map(Box::as_ref)
        .filter(|step| step.wanted(args))
        .filter(|step| {
            args.selects(step.id())
                || (step.always_runs() && !args.skip.iter().any(|id| id == step.id()))
        })
        .collect()
}

fn prepare(args: CliArgs) -> Result<Prepared> {
    let platform = Platform::detect().map_err(|err| Refused(format!("{err:#}")))?;
    if platform.is_linux() && is_root() && std::env::var_os("SUDO_USER").is_some() {
        bail!(Refused(format!(
            "do not run devsetup with sudo.\nIt installs most tools into your home directory and calls sudo itself where root is needed.\nRun it again as your normal user: devsetup {}",
            std::env::args().skip(1).collect::<Vec<_>>().join(" ")
        )));
    }

    set_extra_env("COREPACK_ENABLE_DOWNLOAD_PROMPT", "0");
    set_extra_env("DOTNET_CLI_TELEMETRY_OPTOUT", "1");
    if platform.is_windows() {
        // wsl.exe writes UTF-16 unless told otherwise.
        set_extra_env("WSL_UTF8", "1");
    }
    refresh_path(&platform);

    let steps: Vec<Box<dyn Step>> = all_steps()
        .into_iter()
        .filter(|step| step.supports(&platform))
        .collect();
    let known: Vec<&str> = steps.iter().map(|step| step.id()).collect();
    for id in args.only.iter().chain(&args.skip) {
        if !known.contains(&id.as_str()) {
            bail!(
                "unknown step '{id}' for this platform; available: {}",
                known.join(", ")
            );
        }
    }
    let offering: Vec<&str> = steps
        .iter()
        .filter(|step| step.offers_prerelease(&platform))
        .map(|step| step.id())
        .collect();
    for id in args.prerelease.iter().filter(|id| *id != "all") {
        if !offering.contains(&id.as_str()) {
            bail!(
                "step '{id}' has no prerelease track on this platform; available: {}",
                offering.join(", ")
            );
        }
    }
    Ok(Prepared {
        ctx: Context::new(args, platform, Reporter::new()),
        steps,
    })
}

/// Every step this platform supports, marked with whether `args` select it.
pub fn listing(args: CliArgs) -> Result<Listing> {
    let prepared = prepare(args)?;
    let selected: Vec<&str> = select(&prepared.ctx.args, &prepared.steps)
        .iter()
        .map(|step| step.id())
        .collect();
    let steps = prepared
        .steps
        .iter()
        .map(|step| StepInfo {
            id: step.id().into(),
            label: step.label(&prepared.ctx),
            runs: selected.contains(&step.id()),
            offers_prerelease: step.offers_prerelease(&prepared.ctx.platform),
        })
        .collect();
    Ok(Listing {
        platform: prepared.ctx.platform.describe(),
        steps,
    })
}

/// Runs the selected steps, writes the run log and the summary. Output goes to the console,
/// or to the event sink while one is set.
pub fn execute(args: CliArgs) -> Result<Outcome> {
    let Prepared { mut ctx, steps } = prepare(args)?;
    if ctx.platform.is_windows() && find_program("winget").is_none() {
        bail!(Refused(
            "winget (App Installer) was not found on PATH.\nInstall 'App Installer' from the Microsoft Store or https://github.com/microsoft/winget-cli/releases/latest".into()
        ));
    }
    CANCELLED.store(false, Ordering::SeqCst);
    let selected = select(&ctx.args, &steps);
    let code = run_steps(&mut ctx, &selected);
    let log = ctx.out.log_file();
    end_log();
    Ok(Outcome { code, log })
}

fn run_steps(ctx: &mut Context, selected: &[&dyn Step]) -> i32 {
    let mode = if ctx.dry_run() {
        "dry run"
    } else if ctx.args.skip_updates {
        "install-only run"
    } else {
        "normal run"
    };
    if !ctx.args.no_log {
        let dir = ctx
            .args
            .log_dir
            .clone()
            .unwrap_or_else(|| ctx.platform.home.join("dev_install_logs"));
        let platform = ctx.platform.describe();
        ctx.out.start_log(dir, mode, &platform);
    }

    ctx.out
        .banner(&format!("devsetup — {}", ctx.platform.describe()));
    if ctx.dry_run() {
        ctx.out
            .info("MODE: dry run - nothing will be installed or changed.");
    }
    if ctx.args.skip_updates {
        ctx.out
            .info("MODE: install-only - existing tools will not be updated.");
    }

    let total = selected.len();
    for (index, step) in selected.iter().enumerate() {
        if CANCELLED.load(Ordering::SeqCst) {
            ctx.out.warn("cancelled; the remaining steps were not run");
            break;
        }
        let label = step.label(ctx);
        ctx.out.step(step.id(), index + 1, total, &label);
        if let Err(err) = step.run(ctx) {
            ctx.out.fail(&format!("{err:#}"));
            ctx.out
                .record(step.id(), Status::Failed, "", &format!("{err:#}"));
        }
    }

    let (changed, failed) = ctx.out.finish();
    ctx.out.plain("");
    if ctx.dry_run() {
        ctx.out
            .plain("  Dry run - nothing was installed or changed.");
    }
    if changed > 0 && !ctx.dry_run() {
        ctx.out.plain(
            "  Some tools changed. Open a new terminal so PATH and shell config pick them up.",
        );
    }
    if failed > 0 {
        ctx.out.plain(&format!("  {failed} step(s) failed."));
        return 1;
    }
    ctx.out.plain("  All steps completed.");
    0
}

// ---------------------------------------------------------------------------
// event sink
// ---------------------------------------------------------------------------

type Sink = Box<dyn Fn(Event) + Send>;

/// Where a screen receives the run's output instead of the console; `None` prints again.
static SINK: Mutex<Option<Sink>> = Mutex::new(None);

/// Set by a screen's cancel; the run stops before its next step.
static CANCELLED: AtomicBool = AtomicBool::new(false);

pub fn set_sink(sink: Option<Sink>) {
    *SINK.lock().unwrap_or_else(|poison| poison.into_inner()) = sink;
}

pub fn publishing() -> bool {
    SINK.lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .is_some()
}

pub fn publish(event: Event) {
    if let Some(sink) = SINK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .as_ref()
    {
        sink(event);
    }
}

pub fn cancel() {
    CANCELLED.store(true, Ordering::SeqCst);
}

/// Every step in run order. Order matters: git before anything that clones, the C/C++
/// build tools before the toolchains that link through them, the prompt
/// before the theme that colours it, the shell config last.
fn all_steps() -> Vec<Box<dyn Step>> {
    vec![
        Box::new(SystemUpgradeStep),
        Box::new(GitStep),
        Box::new(BuildToolsStep),
        Box::new(ZshStep),
        Box::new(ClipboardStep),
        Box::new(UvStep),
        Box::new(RustStep),
        Box::new(DotNetStep),
        Box::new(ProtobufStep),
        Box::new(NodeStep),
        Box::new(WslStep),
        Box::new(PodmanStep),
        Box::new(PodmanDesktopStep),
        Box::new(KubeStep),
        Box::new(PromptStep),
        Box::new(ThemeStep),
        Box::new(ShellEnvStep),
    ]
}

// ---------------------------------------------------------------------------
// run log
// ---------------------------------------------------------------------------

/// Opens `path` as the run log and writes `header` to it.
pub fn start_log(path: &Path, header: &str) -> Result<()> {
    let mut file =
        File::create(path).with_context(|| format!("cannot create {}", path.display()))?;
    file.write_all(header.as_bytes())?;
    *LOG.lock().unwrap_or_else(|poison| poison.into_inner()) = Some((path.to_path_buf(), file));
    Ok(())
}

/// Closes the run log, so a later run in the same process starts its own.
pub fn end_log() {
    *LOG.lock().unwrap_or_else(|poison| poison.into_inner()) = None;
}

pub fn log_path() -> Option<PathBuf> {
    LOG.lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .as_ref()
        .map(|(path, _)| path.clone())
}

/// Appends one timestamped line to the run log. A failing log is switched off rather than
/// failing the run: the log is a record of the work, not part of it.
pub fn log_line(text: &str) {
    let mut log = LOG.lock().unwrap_or_else(|poison| poison.into_inner());
    let Some((path, file)) = log.as_mut() else {
        return;
    };
    if let Err(err) = writeln!(file, "{} {text}", utc_timestamp("%H:%M:%S")) {
        eprintln!(
            "warning: writing the log {} failed ({err}); logging disabled",
            path.display()
        );
        *log = None;
    }
}

// ---------------------------------------------------------------------------
// processes
// ---------------------------------------------------------------------------

pub fn set_extra_env(key: &str, value: &str) {
    let mut env = EXTRA_ENV
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    env.retain(|(existing, _)| existing != key);
    env.push((key.to_string(), value.to_string()));
}

fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    if let Some(path) = SEARCH_PATH
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
    {
        command.env("PATH", path);
    }
    for (key, value) in EXTRA_ENV
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .iter()
    {
        command.env(key, value);
    }
    command
}

/// Runs a program to completion with its output captured. `None` if it cannot be started.
pub fn capture(program: &str, args: &[&str]) -> Option<CommandOutput> {
    capture_with_env(program, args, &[])
}

pub fn capture_with_env(
    program: &str,
    args: &[&str],
    env: &[(&str, &str)],
) -> Option<CommandOutput> {
    let Some(resolved) = find_program(program) else {
        log_line(&format!("    $ {program} {} -> not found", args.join(" ")));
        return None;
    };
    let mut command = command(&resolved);
    command.args(args).stdin(Stdio::null());
    for (key, value) in env {
        command.env(key, value);
    }
    let output = command.output().ok()?;
    let code = output.status.code().unwrap_or(-1);
    log_line(&format!(
        "    $ {program} {} -> exit {code}",
        args.join(" ")
    ));
    Some(CommandOutput {
        code,
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// Runs a program with stdin attached to the terminal (so sudo, chsh and installers can
/// prompt), showing its output live and copying it into the run log. While a screen draws
/// the output, the keyboard stays with the screen and the program gets no stdin.
pub fn run_attached(program: &str, args: &[&str]) -> Result<CommandOutput> {
    run_attached_with_env(program, args, &[])
}

pub fn run_attached_with_env(
    program: &str,
    args: &[&str],
    env: &[(&str, &str)],
) -> Result<CommandOutput> {
    let stdin = if publishing() {
        Stdio::null()
    } else {
        Stdio::inherit()
    };
    run_streamed(program, args, env, stdin)
}

/// Announces and runs a non-interactive program, showing its output live and copying it
/// into the run log. The output is also returned for callers that inspect it.
pub fn run_logged(out: &Reporter, program: &str, args: &[&str]) -> Result<CommandOutput> {
    out.info(&format!("{program} {}", args.join(" ")));
    run_streamed(program, args, &[], Stdio::null())
}

fn run_streamed(
    program: &str,
    args: &[&str],
    env: &[(&str, &str)],
    stdin: Stdio,
) -> Result<CommandOutput> {
    let resolved =
        find_program(program).with_context(|| format!("'{program}' was not found on PATH"))?;
    let mut command = command(&resolved);
    command
        .args(args)
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in env {
        command.env(key, value);
    }
    log_line(&format!("    $ {program} {}", args.join(" ")));
    let mut child = command
        .spawn()
        .with_context(|| format!("'{program}' could not be started"))?;
    let stdout = child.stdout.take().context("child stdout missing")?;
    let stderr = child.stderr.take().context("child stderr missing")?;
    let stdout_pump = std::thread::spawn(move || pump(stdout, io::stdout()));
    let stderr_pump = std::thread::spawn(move || pump(stderr, io::stderr()));
    let status = child
        .wait()
        .with_context(|| format!("waiting for '{program}' failed"))?;
    let stdout = stdout_pump.join().unwrap_or_default();
    let stderr = stderr_pump.join().unwrap_or_default();
    let code = status.code().unwrap_or(-1);
    log_line(&format!("    $ {program} -> exit {code}"));
    Ok(CommandOutput {
        code,
        stdout,
        stderr,
    })
}

/// Copies a child's output to the terminal as it arrives (raw, so prompts without a newline
/// show up at once), or to the screen line by line while one draws it, and writes it line
/// by line into the log. Returns everything read.
fn pump(mut source: impl Read, mut terminal: impl Write) -> String {
    let mut buffer = [0u8; 8192];
    let mut collected = Vec::new();
    let mut pending: Vec<u8> = Vec::new();
    loop {
        let read = match source.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        if !publishing() {
            let _ = terminal.write_all(&buffer[..read]);
            let _ = terminal.flush();
        }
        collected.extend_from_slice(&buffer[..read]);
        pending.extend_from_slice(&buffer[..read]);
        while let Some(position) = pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = pending.drain(..=position).collect();
            log_output(&line);
        }
    }
    if !pending.is_empty() {
        log_output(&pending);
    }
    String::from_utf8_lossy(&collected).into_owned()
}

/// Logs one line of child output. For progress bars redrawn with `\r`, only the final state
/// is kept.
fn log_output(bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_end_matches(['\n', '\r']);
    let last = text.rsplit('\r').next().unwrap_or_default();
    for line in clean_lines(last) {
        log_line(&format!("      | {line}"));
        publish(Event::Line {
            kind: LineKind::Output,
            text: line,
        });
    }
}

/// Resolves a program name against the search PATH (and PATHEXT on Windows).
pub fn find_program(name: &str) -> Option<PathBuf> {
    let candidate = Path::new(name);
    if candidate.components().count() > 1 {
        return candidate.is_file().then(|| candidate.to_path_buf());
    }
    let path = SEARCH_PATH
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
        .or_else(|| std::env::var_os("PATH"))?;
    let extensions: Vec<String> = if cfg!(windows) {
        let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        pathext
            .split(';')
            .filter(|ext| !ext.is_empty())
            .map(str::to_lowercase)
            .collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path) {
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
pub fn refresh_path(platform: &Platform) {
    let mut entries: Vec<PathBuf> = Vec::new();
    let home = &platform.home;
    if platform.is_windows() {
        // nvm-windows registers %NVM_HOME%;%NVM_SYMLINK% unexpanded, so adopt those first.
        for name in ["NVM_HOME", "NVM_SYMLINK"] {
            if let Some(value) = registry_env(name) {
                set_extra_env(name, &value);
            }
        }
        for scope in [RegistryScope::Machine, RegistryScope::User] {
            if let Some(path) = registry_value(scope, "Path") {
                entries.extend(std::env::split_paths(&expand_windows_vars(&path)));
            }
        }
        if entries.is_empty() {
            entries.extend(std::env::split_paths(
                &std::env::var_os("PATH").unwrap_or_default(),
            ));
        }
        let extra = [
            home.join(".cargo\\bin"),
            home.join(".local\\bin"),
            home.join(".dotnet\\tools"),
        ];
        entries.extend(extra);
        for name in ["NVM_HOME", "NVM_SYMLINK"] {
            if let Some(value) = extra_env(name) {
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
        let inherited = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .collect::<Vec<_>>();
        entries.extend(
            inherited
                .into_iter()
                .filter(|dir| !(platform.is_wsl && dir.starts_with("/mnt/"))),
        );
    }

    let mut unique: Vec<PathBuf> = Vec::new();
    for entry in entries {
        if !entry.as_os_str().is_empty() && !unique.contains(&entry) {
            unique.push(entry);
        }
    }
    if let Ok(joined) = std::env::join_paths(unique) {
        *SEARCH_PATH
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = Some(joined);
    }
}

/// Windows: makes `dir` part of the PATH every new terminal gets, by appending it to the
/// user PATH in the registry when neither the machine nor the user PATH holds it yet. The
/// value is written as REG_EXPAND_SZ so `%VAR%` entries keep working, and running programs
/// (Explorer, so new terminals) are told the environment changed. Returns whether the user
/// PATH changed (or would change on a dry run).
pub fn ensure_user_path(ctx: &Context, dir: &Path) -> Result<bool> {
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
    if ctx.dry_run() {
        ctx.out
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
    refresh_path(&ctx.platform);
    ctx.out.ok(&format!(
        "added {} to the user PATH (new terminals pick it up)",
        dir.display()
    ));
    Ok(true)
}

/// Sends WM_SETTINGCHANGE("Environment") so Explorer, and the terminals it starts from now
/// on, re-read the registry environment instead of keeping the PATH from their start.
#[cfg(windows)]
fn broadcast_environment_change() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SendMessageTimeoutW(
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: isize,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
    }
    const HWND_BROADCAST: isize = 0xffff;
    const WM_SETTINGCHANGE: u32 = 0x001a;
    const SMTO_ABORTIFHUNG: u32 = 0x0002;
    let area: Vec<u16> = "Environment".encode_utf16().chain([0]).collect();
    let mut result = 0usize;
    // SAFETY: `area` is a NUL-terminated UTF-16 string that outlives the call, and `result`
    // is a valid out pointer; the timeout keeps a hung window from blocking the run.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            area.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            5000,
            &mut result,
        );
    }
}

#[cfg(not(windows))]
fn broadcast_environment_change() {}

fn extra_env(name: &str) -> Option<String> {
    EXTRA_ENV
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.clone())
}

#[derive(Clone, Copy)]
enum RegistryScope {
    Machine,
    User,
}

fn registry_value(scope: RegistryScope, name: &str) -> Option<String> {
    let key = match scope {
        RegistryScope::Machine => {
            r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment"
        }
        RegistryScope::User => r"HKCU\Environment",
    };
    let output = Command::new("reg")
        .args(["query", key, "/v", name])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().find_map(|line| {
        let line = line.trim();
        let rest = line.strip_prefix(name)?.trim_start();
        let (_, value) = rest.split_once("REG_")?;
        let (_, value) = value.split_once(char::is_whitespace)?;
        Some(value.trim().to_string())
    })
}

fn registry_env(name: &str) -> Option<String> {
    registry_value(RegistryScope::Machine, name)
        .or_else(|| registry_value(RegistryScope::User, name))
}

/// Expands `%NAME%` references against the extra environment, then the process environment.
fn expand_windows_vars(text: &str) -> OsString {
    let mut result = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        result.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match extra_env(name).or_else(|| std::env::var(name).ok()) {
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

/// Strips ANSI escapes, carriage returns, spinner frames and progress bars from tool output.
pub fn clean_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| {
            let mut clean = String::new();
            let mut chars = line.chars().peekable();
            while let Some(character) = chars.next() {
                if character == '\x1b' {
                    if chars.peek() == Some(&'[') {
                        chars.next();
                        for next in chars.by_ref() {
                            if next.is_ascii_alphabetic() {
                                break;
                            }
                        }
                    }
                    continue;
                }
                if character != '\r' && character != '\x08' {
                    clean.push(character);
                }
            }
            clean.trim_end().to_string()
        })
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty()
                && !matches!(trimmed, "-" | "\\" | "|" | "/")
                && !trimmed.contains(['█', '▒'])
        })
        .collect()
}

pub fn is_root() -> bool {
    !cfg!(windows) && capture("id", &["-u"]).is_some_and(|run| run.stdout.trim() == "0")
}

/// Whether this Windows process runs elevated (`net session` needs admin rights).
pub fn is_elevated_windows() -> bool {
    capture("net", &["session"]).is_some_and(|run| run.success())
}

/// Windows: the programs (other than devsetup) running from `dir` or below, as
/// `bash.exe ×2, grep.exe`. Installers cannot replace a running exe, and winget reports that
/// only as a generic "installer failed" (Git's even defaults its Retry/Cancel box to Cancel).
/// Empty when nothing runs there or the process list cannot be read.
pub fn busy_programs(dir: &Path) -> String {
    if !cfg!(windows) {
        return String::new();
    }
    let prefix =
        format!("{}\\", dir.display().to_string().trim_end_matches('\\')).replace('\'', "''");
    let script = format!(
        "Get-CimInstance Win32_Process | Where-Object {{ $_.ExecutablePath -and $_.ExecutablePath.StartsWith('{prefix}', 'OrdinalIgnoreCase') }} | ForEach-Object {{ \"$($_.ProcessId) $($_.Name)\" }}"
    );
    let Some(run) = capture(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", &script],
    )
    .filter(|run| run.success()) else {
        return String::new();
    };
    let own = std::process::id().to_string();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for (pid, name) in run
        .stdout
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

/// The folder a winget package installed a program into: the exe's own folder, or its
/// parent when the exe sits in a `bin`/`cmd` shim folder (`Git\cmd\git.exe` -> `Git`).
pub fn install_root(program: &Path) -> Option<PathBuf> {
    let dir = program.parent()?;
    let shim = dir
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("bin") || name.eq_ignore_ascii_case("cmd"));
    if shim {
        dir.parent().map(Path::to_path_buf)
    } else {
        Some(dir.to_path_buf())
    }
}

/// devsetup's own state and generated shell files: `~/.config/devsetup` on every platform.
pub fn state_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(|home| PathBuf::from(home).join(".config").join("devsetup"))
}

pub fn user_name() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "unknown".into())
}

/// Whether a Linux binary belongs to the system package manager (as opposed to `/usr/local`
/// or the home directory).
pub fn system_owned(path: &Path) -> bool {
    path.starts_with("/usr/") && !path.starts_with("/usr/local/")
        || path.starts_with("/bin/")
        || path.starts_with("/sbin/")
}

// ---------------------------------------------------------------------------
// versions
// ---------------------------------------------------------------------------

/// The first dotted version in `text`, e.g. `2.51.0` from `git version 2.51.0.windows.1`.
pub fn first_version(text: &str) -> Option<String> {
    let bytes: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_digit()
            && (index == 0 || !bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == 'v')
        {
            let start = index;
            while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == '.') {
                index += 1;
            }
            let candidate: String = bytes[start..index]
                .iter()
                .collect::<String>()
                .trim_end_matches('.')
                .to_string();
            if candidate.contains('.') {
                // keep a prerelease suffix such as -rc1 attached
                let mut end = index;
                if end < bytes.len() && bytes[end] == '-' {
                    end += 1;
                    while end < bytes.len() && bytes[end].is_ascii_alphanumeric() {
                        end += 1;
                    }
                    return Some(bytes[start..end].iter().collect());
                }
                return Some(candidate);
            }
        }
        index += 1;
    }
    None
}

/// The leading numeric parts of a version (`33.0-rc1` -> `[33, 0]`).
pub fn version_parts(text: &str) -> Option<Vec<u64>> {
    let version = first_version(text).or_else(|| {
        text.trim()
            .trim_start_matches('v')
            .parse::<u64>()
            .ok()
            .map(|major| major.to_string())
    })?;
    let numeric = version.split('-').next().unwrap_or_default();
    let parts: Vec<u64> = numeric
        .split('.')
        .map_while(|part| part.parse().ok())
        .collect();
    (!parts.is_empty()).then_some(parts)
}

/// `Some(actual >= minimum)`, or `None` when either side has no version in it.
pub fn version_at_least(actual: &str, minimum: &str) -> Option<bool> {
    let (mut actual, mut minimum) = (version_parts(actual)?, version_parts(minimum)?);
    let length = actual.len().max(minimum.len());
    actual.resize(length, 0);
    minimum.resize(length, 0);
    Some(actual >= minimum)
}

pub fn same_version(left: &str, right: &str) -> bool {
    version_at_least(left, right) == Some(true) && version_at_least(right, left) == Some(true)
}

/// Sort key that also orders the prerelease suffix `version_parts` drops:
/// `11.0.100-preview.7` < `11.0.100-rc.1` < `11.0.100-rc.2` < `11.0.100`. Trailing zero
/// parts do not count (`2.6.1.0` == `2.6.1`), and `rc1`, `rc-1` and `rc.1` are the same.
pub fn release_order(version: &str) -> (Vec<u64>, bool, Vec<(u64, String)>) {
    let version = version.trim().trim_start_matches('v');
    let (numeric, prerelease) = match version.split_once('-') {
        Some((numeric, prerelease)) => (numeric, Some(prerelease)),
        None => (version, None),
    };
    let mut numbers: Vec<u64> = numeric
        .split('.')
        .map_while(|part| part.parse().ok())
        .collect();
    while numbers.last() == Some(&0) {
        numbers.pop();
    }
    let mut labels = Vec::new();
    for chunk in prerelease
        .unwrap_or_default()
        .split(|c: char| !c.is_ascii_alphanumeric())
    {
        let mut rest = chunk;
        while let Some(first) = rest.chars().next() {
            let digits = first.is_ascii_digit();
            let end = rest
                .find(|c: char| c.is_ascii_digit() != digits)
                .unwrap_or(rest.len());
            let (token, tail) = rest.split_at(end);
            labels.push(if digits {
                (token.parse().unwrap_or(u64::MAX), String::new())
            } else {
                (0, token.to_lowercase())
            });
            rest = tail;
        }
    }
    (numbers, prerelease.is_none(), labels)
}

/// Whether `candidate` is a later release than `current`, prereleases included.
pub fn newer_release(candidate: &str, current: &str) -> bool {
    release_order(candidate) > release_order(current)
}

/// Runs `program args` and returns the first version in its output.
pub fn tool_version(program: &str, args: &[&str]) -> Option<String> {
    capture(program, args).and_then(|run| first_version(&run.combined()))
}

// ---------------------------------------------------------------------------
// time
// ---------------------------------------------------------------------------

/// Formats the current UTC time; supports `%Y %m %d %H %M %S`.
pub fn utc_timestamp(format: &str) -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (hour, minute, second) = (rest / 3600, rest % 3600 / 60, rest % 60);

    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    format
        .replace("%Y", &format!("{year:04}"))
        .replace("%m", &format!("{month:02}"))
        .replace("%d", &format!("{day:02}"))
        .replace("%H", &format!("{hour:02}"))
        .replace("%M", &format!("{minute:02}"))
        .replace("%S", &format!("{second:02}"))
}

// ---------------------------------------------------------------------------
// files, archives, checksums
// ---------------------------------------------------------------------------

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub fn verify_sha256(path: &Path, expected: &str) -> Result<()> {
    let actual = sha256_file(path)?;
    let expected = expected.trim().to_lowercase();
    if actual != expected {
        bail!(
            "checksum mismatch for {} — refusing to install",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
    }
    Ok(())
}

/// Finds a file's hash in a `<hash>  <name>` (or `<hash> *<name>`) checksum list.
pub fn checksum_from_list(list: &str, file_name: &str) -> Option<String> {
    list.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let (hash, name) = (parts.next()?, parts.next()?);
        (name.trim_start_matches('*') == file_name).then(|| hash.to_string())
    })
}

/// Extracts the single entry whose path ends with `entry_suffix` from a `.tar.gz`.
pub fn extract_tar_gz_entry(archive: &Path, entry_suffix: &str, destination: &Path) -> Result<()> {
    let file = File::open(archive).with_context(|| format!("cannot open {}", archive.display()))?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_string_lossy().into_owned();
        if path == entry_suffix || path.ends_with(&format!("/{entry_suffix}")) {
            let mut output = File::create(destination)
                .with_context(|| format!("cannot create {}", destination.display()))?;
            io::copy(&mut entry, &mut output)?;
            return Ok(());
        }
    }
    bail!("'{entry_suffix}' not found in {}", archive.display())
}

/// Extracts every zip entry for which `pick` returns a relative output path.
pub fn extract_zip(
    archive: &Path,
    destination: &Path,
    pick: impl Fn(&str) -> Option<PathBuf>,
) -> Result<usize> {
    let file = File::open(archive).with_context(|| format!("cannot open {}", archive.display()))?;
    let mut zip = zip::ZipArchive::new(file)
        .with_context(|| format!("{} is not a zip archive", archive.display()))?;
    let mut extracted = 0;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        if entry.is_dir() {
            continue;
        }
        let Some(safe_name) = entry.enclosed_name() else {
            continue;
        };
        let Some(relative) = pick(&safe_name.to_string_lossy().replace('\\', "/")) else {
            continue;
        };
        let target = destination.join(relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        remove_existing(&target)?;
        let mut output =
            File::create(&target).with_context(|| format!("cannot create {}", target.display()))?;
        io::copy(&mut entry, &mut output)?;
        extracted += 1;
    }
    Ok(extracted)
}

/// Deletes a file about to be replaced. Opening it for writing is not enough: files from
/// release archives are often read-only (e.g. mode 555 after a manual `unzip`), and only the
/// directory's permissions decide whether the file may be removed and recreated.
fn remove_existing(path: &Path) -> Result<()> {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if metadata.permissions().readonly() {
        // Windows refuses to delete read-only files; Unix ignores this for deletion.
        let mut permissions = metadata.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }
    fs::remove_file(path).with_context(|| format!("cannot replace {}", path.display()))
}

/// Copies `source` to `destination` and marks it executable.
pub fn install_executable(source: &Path, destination: &Path) -> Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    // Copy to a temporary name and rename, so a running binary is never half-overwritten.
    let staging = destination.with_extension("devsetup-new");
    fs::copy(source, &staging).with_context(|| format!("cannot write {}", staging.display()))?;
    make_executable(&staging)?;
    remove_existing(destination)?;
    fs::rename(&staging, destination)
        .with_context(|| format!("cannot replace {}", destination.display()))?;
    Ok(())
}

#[cfg(unix)]
pub fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .with_context(|| format!("cannot chmod {}", path.display()))
}

#[cfg(not(unix))]
pub fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .with_context(|| format!("cannot chmod {}", path.display()))
}

#[cfg(not(unix))]
pub fn set_mode(_path: &Path, _mode: u32) -> Result<()> {
    Ok(())
}

/// A fresh scratch directory for downloads, removed by the caller via `remove_dir_all`.
pub fn temp_dir(label: &str) -> Result<PathBuf> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("devsetup-{label}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir)
}

/// Copies `path` to `path.bak-<timestamp>` and says so.
pub fn backup_file(ctx: &Context, path: &Path, reason: &str) -> Result<()> {
    if !path.is_file() {
        return Ok(());
    }
    // Several edits can hit one file within a second; never let a later backup overwrite
    // an earlier one, which may hold the user's original.
    let stem = format!("{}.bak-{}", path.display(), utc_timestamp("%Y%m%d%H%M%S"));
    let mut backup = PathBuf::from(&stem);
    let mut suffix = 1;
    while backup.exists() {
        backup = PathBuf::from(format!("{stem}-{suffix}"));
        suffix += 1;
    }
    fs::copy(path, &backup).with_context(|| format!("cannot back up {}", path.display()))?;
    ctx.out.info(&format!(
        "backed up {} -> {} ({reason})",
        path.display(),
        backup.display()
    ));
    Ok(())
}

/// Compares file contents ignoring CR, so a CRLF checkout still counts as identical.
pub fn same_text(left: &str, right: &str) -> bool {
    left.replace('\r', "") == right.replace('\r', "")
}

/// With `--no-config`, announces that a config part is skipped and returns true.
pub fn skip_config(ctx: &mut Context, tool: &str, what: &str) -> bool {
    if !ctx.args.no_config {
        return false;
    }
    ctx.out
        .skip(&format!("{what}: left untouched (--no-config)"));
    ctx.out.record(tool, Status::Skipped, "", "--no-config");
    true
}

/// Makes `path` hold the bundled `content` exactly: writes it when missing, leaves an
/// identical file alone, and replaces a different one after backing it up. The bundled
/// configs are the source of truth; to keep a local change, put it into the bundle.
pub fn ensure_file(ctx: &mut Context, tool: &str, path: &Path, content: &str) -> Result<()> {
    if skip_config(ctx, tool, &path.display().to_string()) {
        return Ok(());
    }
    let existing = fs::read_to_string(path).ok();
    match existing {
        Some(current) if same_text(&current, content) => {
            ctx.out.ok(&format!("{} is current", path.display()));
            ctx.out
                .record(tool, Status::UpToDate, "", &path.display().to_string());
        }
        existing => {
            let status = if existing.is_some() {
                Status::Updated
            } else {
                Status::Installed
            };
            if ctx.dry_run() {
                ctx.out.act(&format!("would write {}", path.display()));
                let would = if existing.is_some() {
                    Status::WouldUpdate
                } else {
                    Status::WouldInstall
                };
                ctx.out.record(tool, would, "", &path.display().to_string());
                return Ok(());
            }
            if existing.is_some() {
                ctx.out.info(&format!(
                    "{} differs from the bundled version; replacing it",
                    path.display()
                ));
                backup_file(ctx, path, "replaced by the bundled version")?;
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("cannot create {}", parent.display()))?;
            }
            fs::write(path, content).with_context(|| format!("cannot write {}", path.display()))?;
            ctx.out.ok(&format!("wrote {}", path.display()));
            ctx.out
                .record(tool, status, "", &path.display().to_string());
        }
    }
    Ok(())
}

/// Writes `new` to `path` if it differs, backing up the old version first. Returns whether
/// anything changed (or would change, in a dry run).
pub fn write_if_changed(ctx: &Context, path: &Path, new: &str, reason: &str) -> Result<bool> {
    let old = fs::read_to_string(path).unwrap_or_default();
    if old == new {
        return Ok(false);
    }
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would update {} ({reason})", path.display()));
        return Ok(true);
    }
    backup_file(ctx, path, reason)?;
    fs::write(path, new).with_context(|| format!("cannot write {}", path.display()))?;
    ctx.out
        .ok(&format!("updated {} ({reason})", path.display()));
    Ok(true)
}

/// Adds plugins to a single-line `plugins=(...)` in `.zshrc`. Multi-line or repeated
/// definitions are too risky to rewrite blindly; those get a warning instead.
pub fn add_omz_plugins(ctx: &Context, zshrc: &Path, plugins: &[&str]) -> Result<()> {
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
        ctx.out.warn(&format!(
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
        ctx.out.warn(&format!(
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
        ctx.out.ok(&format!(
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
    write_if_changed(
        ctx,
        zshrc,
        &new_text,
        &format!("enable oh-my-zsh plugins: {}", missing.join(" ")),
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// shared install flows
// ---------------------------------------------------------------------------

/// Detect / install / update a tool that comes from the system package manager.
pub fn ensure_system_package(
    ctx: &mut Context,
    tool: &str,
    package: &str,
    program: &str,
    version_args: &[&str],
) -> Result<()> {
    let manager = ctx
        .package_manager
        .ok_or_else(|| anyhow!("no package manager on this platform"))?;
    ctx.out
        .phase(&format!("A) Checking whether {tool} is installed"));
    let found = find_program(program);

    let Some(location) = found else {
        ctx.out.info(&format!("{program} was not found on PATH."));
        ctx.out
            .phase(&format!("B) Installing {tool} via {}", manager.name()));
        if ctx.dry_run() {
            ctx.out
                .act(&format!("would install {package} via {}", manager.name()));
            ctx.out.record(tool, Status::WouldInstall, "", "");
            return Ok(());
        }
        ensure_package_lists(ctx)?;
        manager.install(package, &ctx.out)?;
        refresh_path(&ctx.platform);
        let version = tool_version(program, version_args).unwrap_or_default();
        if find_program(program).is_none() {
            ctx.out.warn(&format!(
                "{tool} installed, but not yet visible on PATH. Open a new terminal."
            ));
            ctx.out
                .record(tool, Status::Installed, "", "restart terminal for PATH");
        } else {
            ctx.out.ok(&format!("{tool} {version} installed."));
            ctx.out.record(tool, Status::Installed, &version, "");
        }
        return Ok(());
    };

    let current = tool_version(program, version_args).unwrap_or_else(|| "unknown".into());
    ctx.out
        .ok(&format!("{tool} {current} found at {}", location.display()));
    if ctx.args.skip_updates {
        ctx.out.skip("Update check suppressed by --skip-updates.");
        ctx.out.record(tool, Status::Skipped, &current, "");
        return Ok(());
    }

    ctx.out
        .phase(&format!("B) Checking for a newer {tool} release"));
    if !manager.is_installed(package) {
        ctx.out.warn(&format!(
            "This {tool} was not installed by {} — leaving it alone to avoid a second copy.",
            manager.name()
        ));
        ctx.out.record(
            tool,
            Status::Skipped,
            &current,
            &format!("not {}-managed", manager.name()),
        );
        return Ok(());
    }
    if manager != crate::data_structures::PackageManager::Winget && !ctx.dry_run() {
        ensure_package_lists(ctx)?;
    }
    if !manager.upgrade_available(package, &ctx.out) {
        ctx.out.ok(&format!("{tool} is up to date ({current})."));
        ctx.out.record(tool, Status::UpToDate, &current, "");
        return Ok(());
    }
    let latest = manager
        .available_version(package)
        .unwrap_or_else(|| "newer version".into());
    ctx.out
        .info(&format!("Update available: {current} -> {latest}"));

    ctx.out.phase(&format!("C) Updating {tool}"));
    if manager == crate::data_structures::PackageManager::Pacman {
        ctx.out
            .warn("Arch does not support upgrading single packages (partial upgrade).");
        ctx.out.info(&format!(
            "update the whole system instead: {}",
            manager.upgrade_hint()
        ));
        ctx.out.record(
            tool,
            Status::Skipped,
            &current,
            &format!("-> {latest} via system upgrade"),
        );
        return Ok(());
    }
    let busy = if manager == crate::data_structures::PackageManager::Winget {
        install_root(&location)
            .map(|root| busy_programs(&root))
            .unwrap_or_default()
    } else {
        String::new()
    };
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would upgrade {package} via {}", manager.name()));
        let note = if busy.is_empty() {
            format!("-> {latest}")
        } else {
            format!("-> {latest} (close first: {busy})")
        };
        ctx.out.record(tool, Status::WouldUpdate, &current, &note);
        return Ok(());
    }
    if !busy.is_empty() {
        ctx.out.warn(&format!(
            "{tool} is in use ({busy}); its installer cannot replace running files."
        ));
        ctx.out
            .info("Close those windows/programs and re-run devsetup to update.");
        ctx.out.record(
            tool,
            Status::Skipped,
            &current,
            &format!("-> {latest} blocked: in use by {busy}"),
        );
        return Ok(());
    }
    manager.upgrade(package, &ctx.out)?;
    refresh_path(&ctx.platform);
    let new = tool_version(program, version_args).unwrap_or_else(|| latest.clone());
    ctx.out.ok(&format!("{tool} updated: {current} -> {new}"));
    ctx.out
        .record(tool, Status::Updated, &new, &format!("was {current}"));
    Ok(())
}

/// Installs the system libraries a toolchain needs at runtime but whose own installer does
/// not provide (e.g. ICU for .NET, libatomic for Node), so minimal systems work too.
pub fn ensure_prerequisites(
    ctx: &mut Context,
    purpose: &str,
    apt: &[&str],
    pacman: &[&str],
) -> Result<()> {
    let Some(manager) = ctx.package_manager else {
        return Ok(());
    };
    let wanted = match manager {
        crate::data_structures::PackageManager::Apt => apt,
        crate::data_structures::PackageManager::Pacman => pacman,
        crate::data_structures::PackageManager::Winget => return Ok(()),
    };
    let missing: Vec<&str> = wanted
        .iter()
        .copied()
        .filter(|package| !manager.is_installed(package))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    ctx.out.info(&format!(
        "{purpose} needs system packages: {}",
        missing.join(" ")
    ));
    if ctx.dry_run() {
        ctx.out.act(&format!(
            "would install via {}: {}",
            manager.name(),
            missing.join(" ")
        ));
        return Ok(());
    }
    ensure_package_lists(ctx)?;
    for package in missing {
        manager.install(package, &ctx.out)?;
    }
    Ok(())
}

/// `apt-get update`, at most once per run.
pub fn ensure_package_lists(ctx: &mut Context) -> Result<()> {
    if ctx.apt_refreshed || ctx.package_manager != Some(crate::data_structures::PackageManager::Apt)
    {
        return Ok(());
    }
    if let Some(manager) = ctx.package_manager {
        manager.refresh(&ctx.out)?;
    }
    ctx.apt_refreshed = true;
    Ok(())
}

/// Clones a git repository, or fast-forwards an existing clone to its upstream.
pub fn ensure_git_checkout(ctx: &mut Context, tool: &str, url: &str, dir: &Path) -> Result<()> {
    let dir_text = dir.to_string_lossy().into_owned();
    if !dir.join(".git").exists() {
        if dir.exists() {
            ctx.out.warn(&format!(
                "{} exists but is not a git checkout — leaving it alone",
                dir.display()
            ));
            ctx.out
                .record(tool, Status::Skipped, "", "not a git checkout");
            return Ok(());
        }
        if ctx.dry_run() {
            ctx.out
                .act(&format!("would run: git clone --depth=1 {url} {dir_text}"));
            ctx.out.record(tool, Status::WouldInstall, "", "");
            return Ok(());
        }
        let run = run_logged(&ctx.out, "git", &["clone", "--depth=1", url, &dir_text])?;
        if !run.success() {
            bail!("git clone of {url} failed with exit code {}", run.code);
        }
        let head = git_head(dir);
        ctx.out.ok(&format!("{tool} cloned into {}", dir.display()));
        ctx.out.record(tool, Status::Installed, &head, "");
        return Ok(());
    }

    let head = git_head(dir);
    ctx.out
        .ok(&format!("{tool} found at {} ({head})", dir.display()));
    if ctx.args.skip_updates {
        ctx.out.record(tool, Status::Skipped, &head, "");
        return Ok(());
    }
    let fetch = capture("git", &["-C", &dir_text, "fetch", "--quiet"]);
    if !fetch.as_ref().is_some_and(CommandOutput::success) {
        ctx.out.warn("git fetch failed; cannot check for updates");
        ctx.out.record(tool, Status::Skipped, &head, "fetch failed");
        return Ok(());
    }
    let behind = capture(
        "git",
        &["-C", &dir_text, "rev-list", "--count", "HEAD..@{u}"],
    )
    .and_then(|run| run.stdout.trim().parse::<u64>().ok())
    .unwrap_or(0);
    if behind == 0 {
        ctx.out.ok(&format!("{tool} is up to date ({head})."));
        ctx.out.record(tool, Status::UpToDate, &head, "");
        return Ok(());
    }
    ctx.out.info(&format!("{behind} new commit(s) upstream"));
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: git -C {dir_text} pull --ff-only"));
        ctx.out.record(
            tool,
            Status::WouldUpdate,
            &head,
            &format!("{behind} commits behind"),
        );
        return Ok(());
    }
    let pull = run_logged(
        &ctx.out,
        "git",
        &["-C", &dir_text, "pull", "--ff-only", "--quiet"],
    )?;
    if !pull.success() {
        ctx.out
            .warn("fast-forward failed (local changes in the checkout?); leaving it as is");
        ctx.out
            .record(tool, Status::Skipped, &head, "pull --ff-only failed");
        return Ok(());
    }
    let new = git_head(dir);
    ctx.out.ok(&format!("{tool} updated: {head} -> {new}"));
    ctx.out
        .record(tool, Status::Updated, &new, &format!("was {head}"));
    Ok(())
}

fn git_head(dir: &Path) -> String {
    capture(
        "git",
        &["-C", &dir.to_string_lossy(), "rev-parse", "--short", "HEAD"],
    )
    .map(|run| run.stdout.trim().to_string())
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prereleases_sort_before_their_release() {
        let order = [
            "11.0.100-preview.7.25380.108",
            "11.0.100-rc.1.25451.107",
            "11.0.100-rc.2.25502.107",
            "11.0.100",
            "11.0.101",
        ];
        assert!(order.windows(2).all(|pair| newer_release(pair[1], pair[0])));
    }

    #[test]
    fn release_spellings_compare_equal() {
        assert_eq!(release_order("2.6.1.0"), release_order("v2.6.1"));
        assert_eq!(release_order("34.0-rc1"), release_order("34.0-rc-1"));
        assert!(newer_release("1.92.0-beta.10", "1.92.0-beta.9"));
    }
}
