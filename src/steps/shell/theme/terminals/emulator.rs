use std::fs;

use anyhow::Result;

use crate::context::Context;
use crate::options::palette::Palette;
use crate::steps::shell::theme::terminals::alacritty::alacritty_files;
use crate::steps::shell::theme::terminals::config_files::write_files;
use crate::steps::shell::theme::terminals::ghostty::ghostty_files;
use crate::steps::shell::theme::terminals::gnome_terminal::gnome_terminal;
use crate::steps::shell::theme::terminals::kitty::kitty_files;
use crate::steps::shell::theme::terminals::konsole::konsole_files;
use crate::steps::shell::theme::windows;
use crate::system::Environment;

/// A terminal emulator devsetup knows how to theme on Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emulator {
    Alacritty,
    Ghostty,
    Kitty,
    GnomeTerminal,
    Konsole,
    /// Windows Terminal around a WSL shell: its Windows settings files are themed via /mnt/c.
    WindowsTerminal,
}

/// Variables each terminal sets for the programs it starts, checked in this order.
const MARKERS: [(&str, Emulator); 8] = [
    ("WT_SESSION", Emulator::WindowsTerminal),
    ("KITTY_WINDOW_ID", Emulator::Kitty),
    ("GHOSTTY_RESOURCES_DIR", Emulator::Ghostty),
    ("ALACRITTY_WINDOW_ID", Emulator::Alacritty),
    ("ALACRITTY_SOCKET", Emulator::Alacritty),
    ("KONSOLE_VERSION", Emulator::Konsole),
    ("GNOME_TERMINAL_SCREEN", Emulator::GnomeTerminal),
    ("GNOME_TERMINAL_SERVICE", Emulator::GnomeTerminal),
];

/// Process names of the terminals, for when the environment does not say (tmux, sudo, ssh).
const PROCESSES: [(&str, Emulator); 5] = [
    ("alacritty", Emulator::Alacritty),
    ("ghostty", Emulator::Ghostty),
    ("kitty", Emulator::Kitty),
    ("gnome-terminal-", Emulator::GnomeTerminal),
    ("konsole", Emulator::Konsole),
];

/// Enough to pass any shell, tmux and sudo between devsetup and its terminal.
const MAX_ANCESTORS: usize = 16;

impl Emulator {
    /// The terminal devsetup is running in, from the environment it inherited.
    pub fn detect(env: &Environment) -> Option<Self> {
        MARKERS
            .iter()
            .find(|(variable, _)| env.variable(variable).is_some())
            .map(|(_, terminal)| *terminal)
            .or_else(Self::from_ancestors)
    }

    /// The first terminal among devsetup's parent processes.
    fn from_ancestors() -> Option<Self> {
        std::iter::successors(parent_of(std::process::id()), |pid| parent_of(*pid))
            .take(MAX_ANCESTORS)
            .filter_map(process_name)
            .find_map(|name| {
                PROCESSES
                    .iter()
                    .find(|(prefix, _)| name.starts_with(prefix))
                    .map(|(_, emulator)| *emulator)
            })
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Emulator::Alacritty => "Alacritty",
            Emulator::Ghostty => "Ghostty",
            Emulator::Kitty => "kitty",
            Emulator::GnomeTerminal => "GNOME Terminal",
            Emulator::Konsole => "Konsole",
            Emulator::WindowsTerminal => "Windows Terminal",
        }
    }

    pub fn apply(self, ctx: &mut Context, palette: &Palette) -> Result<()> {
        let home = ctx.platform.home().to_path_buf();
        match self {
            Emulator::Alacritty => write_files(ctx, alacritty_files(&home, palette)),
            Emulator::Ghostty => write_files(ctx, ghostty_files(&home, palette)),
            Emulator::Kitty => write_files(ctx, kitty_files(&home, palette)),
            Emulator::Konsole => write_files(ctx, konsole_files(&home, palette)),
            Emulator::GnomeTerminal => gnome_terminal(ctx, palette),
            Emulator::WindowsTerminal => windows::windows_terminal_from_wsl(ctx, palette),
        }
    }
}

/// The parent of `pid` from `/proc/<pid>/stat`; the name field may hold spaces, so the
/// parent is read after its closing parenthesis.
fn parent_of(pid: u32) -> Option<u32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after_name = &stat[stat.rfind(')')? + 1..];
    after_name
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
        .filter(|parent| *parent > 1)
}

fn process_name(pid: u32) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|name| name.trim().to_string())
}
