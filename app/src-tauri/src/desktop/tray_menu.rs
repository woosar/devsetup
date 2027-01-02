use std::time::SystemTime;

use chrono::{DateTime, Local};
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder};
use tauri::{AppHandle, Wry};

use crate::tracking::{Activity, Overview, Standing, ToolStatus};

/// What a click in the menu asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Open,
    CheckNow,
    Update,
    Quit,
}

/// What the menu is there for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuContent {
    /// The popup shows the tools.
    Commands,
    /// There is no popup, so the menu shows them.
    ToolsAndCommands,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MenuEntry {
    Command {
        command: TrayCommand,
        label: String,
    },
    /// Only text, or a command that isn't possible now.
    Note(String),
    Separator,
}

impl TrayCommand {
    const ALL: [Self; 4] = [Self::Open, Self::CheckNow, Self::Update, Self::Quit];

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.id() == id)
    }

    fn id(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::CheckNow => "check",
            Self::Update => "update",
            Self::Quit => "quit",
        }
    }

    fn entry(self, label: impl Into<String>) -> MenuEntry {
        MenuEntry::Command {
            command: self,
            label: label.into(),
        }
    }

    /// The entry while the app is idle; during a check or a run it can't be chosen.
    fn entry_if_idle(self, label: impl Into<String>, activity: Activity) -> MenuEntry {
        match activity {
            Activity::Idle => self.entry(label),
            Activity::Checking | Activity::Running => MenuEntry::Note(label.into()),
        }
    }
}

pub fn build(
    app: &AppHandle,
    overview: &Overview,
    content: MenuContent,
) -> tauri::Result<Menu<Wry>> {
    entries(overview, content)
        .into_iter()
        .try_fold(MenuBuilder::new(app), |menu, entry| {
            tauri::Result::Ok(match entry {
                MenuEntry::Command { command, label } => {
                    menu.item(&MenuItemBuilder::with_id(command.id(), escaped(&label)).build(app)?)
                }
                MenuEntry::Note(text) => menu.item(
                    &MenuItemBuilder::new(escaped(&text))
                        .enabled(false)
                        .build(app)?,
                ),
                MenuEntry::Separator => menu.separator(),
            })
        })?
        .build()
}

/// A single `&` would underline the next letter.
fn escaped(label: &str) -> String {
    label.replace('&', "&&")
}

fn entries(overview: &Overview, content: MenuContent) -> Vec<MenuEntry> {
    let activity = overview.activity();
    let commands = [
        TrayCommand::Open.entry("Open devsetup"),
        TrayCommand::CheckNow.entry_if_idle("Check now", activity),
        MenuEntry::Separator,
        TrayCommand::Quit.entry("Quit"),
    ];
    let list = match content {
        MenuContent::Commands => Vec::new(),
        MenuContent::ToolsAndCommands => list(overview),
    };
    list.into_iter().chain(commands).collect()
}

/// The time of the last check, the tools with the updates on top, and Update.
fn list(overview: &Overview) -> Vec<MenuEntry> {
    let (outdated, others): (Vec<&ToolStatus>, Vec<&ToolStatus>) = overview
        .tools()
        .iter()
        .partition(|status| status.standing() == Standing::Outdated);
    let update = match overview.updates().len() {
        0 if outdated.is_empty() => MenuEntry::Note("No updates".into()),
        0 => MenuEntry::Note("No updates for selected steps".into()),
        count => {
            TrayCommand::Update.entry_if_idle(format!("Update ({count})"), overview.activity())
        }
    };
    [
        vec![MenuEntry::Note(headline(overview))],
        group(&outdated),
        group(&others),
        vec![MenuEntry::Separator, update],
    ]
    .concat()
}

/// A separator and the tools, or nothing. A click on a tool opens the window.
fn group(tools: &[&ToolStatus]) -> Vec<MenuEntry> {
    if tools.is_empty() {
        return Vec::new();
    }
    std::iter::once(MenuEntry::Separator)
        .chain(
            tools
                .iter()
                .map(|status| TrayCommand::Open.entry(status.to_string())),
        )
        .collect()
}

fn headline(overview: &Overview) -> String {
    match (overview.activity(), overview.checked_at()) {
        (Activity::Checking, _) => "Checking…".into(),
        (Activity::Running, _) => "A run is in progress".into(),
        (Activity::Idle, Some(at)) => format!("Last check: {}", local_time(at)),
        (Activity::Idle, None) => "Not checked yet".into(),
    }
}

/// With the day, because the menu isn't built again when the next one starts.
fn local_time(at: SystemTime) -> String {
    DateTime::<Local>::from(at)
        .format("%-d %b, %H:%M")
        .to_string()
}

#[cfg(test)]
mod tests {
    use devsetup::Step;

    use super::*;
    use crate::tracking::{Announced, KnownTools};

    fn overview(activity: Activity) -> Overview {
        let status = |step, tool: &str, latest: &str, standing| {
            ToolStatus::new(step, tool.into(), "1".into(), latest.into(), standing)
        };
        let known = KnownTools::new(
            None,
            vec![
                status(Step::Git, "Git", "1", Standing::Current),
                status(Step::Uv, "uv", "2", Standing::Outdated),
            ],
            Announced::default(),
        );
        Overview::new(&known, &[Step::Git, Step::Uv], activity)
    }

    #[test]
    fn the_list_has_updates_on_top() {
        let entries = entries(&overview(Activity::Idle), MenuContent::ToolsAndCommands);
        assert_eq!(
            entries,
            [
                MenuEntry::Note("Not checked yet".into()),
                MenuEntry::Separator,
                TrayCommand::Open.entry("uv 1 → 2"),
                MenuEntry::Separator,
                TrayCommand::Open.entry("Git 1"),
                MenuEntry::Separator,
                TrayCommand::Update.entry("Update (1)"),
                TrayCommand::Open.entry("Open devsetup"),
                TrayCommand::CheckNow.entry("Check now"),
                MenuEntry::Separator,
                TrayCommand::Quit.entry("Quit"),
            ]
        );
    }

    #[test]
    fn a_run_leaves_only_open_and_quit() {
        let commands: Vec<TrayCommand> =
            entries(&overview(Activity::Running), MenuContent::Commands)
                .into_iter()
                .filter_map(|entry| match entry {
                    MenuEntry::Command { command, .. } => Some(command),
                    MenuEntry::Note(_) | MenuEntry::Separator => None,
                })
                .collect();
        assert_eq!(commands, [TrayCommand::Open, TrayCommand::Quit]);
    }

    #[test]
    fn every_id_leads_back_to_its_command() {
        for command in TrayCommand::ALL {
            assert_eq!(TrayCommand::from_id(command.id()), Some(command));
        }
    }
}
