use std::time::Duration;

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::symbols::border;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use crate::options::RunMode;
use crate::restart::Session;
use crate::setup::{OutputLine, Tone};
use crate::tui::app::{App, Screen, Stage};
use crate::tui::tone::{ACCENT, BG, BORDER, DIM, FG, SELECTED_BG, ToneColor};

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub fn spinner(tick: usize) -> &'static str {
    SPINNER[tick % SPINNER.len()]
}

pub fn fg(tone: Tone) -> Style {
    Style::new().fg(tone.color())
}

pub fn dim() -> Style {
    Style::new().fg(DIM)
}

pub fn bold(tone: Tone) -> Style {
    fg(tone).add_modifier(Modifier::BOLD)
}

pub fn paint_background(frame: &mut Frame) {
    frame.render_widget(Block::new().style(Style::new().bg(BG).fg(FG)), frame.area());
}

/// How much a pane stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneStyle {
    /// The accent border and a bold title: the keys work here, or it needs attention.
    Focused,
    Quiet,
}

/// A rounded pane.
pub fn pane(title: String, style: PaneStyle) -> Block<'static> {
    let (border_color, title_style) = match style {
        PaneStyle::Focused => (ACCENT, bold(Tone::Install)),
        PaneStyle::Quiet => (BORDER, dim()),
    };
    Block::bordered()
        .border_set(border::ROUNDED)
        .border_style(Style::new().fg(border_color))
        .title(Span::styled(format!(" {title} "), title_style))
}

/// Whether the cursor is on a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowStyle {
    Cursor,
    Normal,
}

impl RowStyle {
    /// Without a `cursor`, no row has it.
    pub fn at(index: usize, cursor: Option<usize>) -> Self {
        if cursor == Some(index) {
            Self::Cursor
        } else {
            Self::Normal
        }
    }

    pub fn style(self) -> Style {
        match self {
            Self::Cursor => Style::new().bg(SELECTED_BG),
            Self::Normal => Style::new(),
        }
    }
}

/// Pads or cuts `text` to exactly `width` columns.
pub fn cell(text: &str, width: usize) -> String {
    let cut: String = text.chars().take(width.saturating_sub(1)).collect();
    format!("{cut:width$}")
}

/// The window of `lines` that keeps line `focus` visible in `height` rows.
pub fn scrolled<T>(lines: Vec<T>, focus: usize, height: usize) -> Vec<T> {
    let offset = (focus + 1).saturating_sub(height);
    lines.into_iter().skip(offset).take(height).collect()
}

/// The first line of the last window over `count` lines, so as far as they scroll.
pub fn last_start(count: usize, height: usize) -> usize {
    count.saturating_sub(height)
}

/// The last `height` lines, or the window starting at `offset` when not following.
pub fn window<T>(lines: Vec<T>, height: usize, offset: Option<usize>) -> Vec<T> {
    let last_start = last_start(lines.len(), height);
    let start = offset.map_or(last_start, |offset| offset.min(last_start));
    lines.into_iter().skip(start).take(height).collect()
}

pub fn inner_height(area: Rect) -> usize {
    usize::from(area.height.saturating_sub(2))
}

/// One devsetup output line with its marker coloured the way devsetup colours it.
pub fn output_line(line: &OutputLine) -> Line<'static> {
    let (marker, marker_tone) = line.marker();
    Line::from(vec![
        Span::styled(format!("  {marker}"), fg(marker_tone)),
        Span::styled(line.text().to_string(), fg(line.text_tone())),
    ])
}

pub const HEADER_HEIGHT: u16 = 2;

/// The context on the left, the setup stepper on the right and, below, what to do now.
pub fn header(frame: &mut Frame, area: Rect, app: &App, context: Vec<Span<'static>>) {
    let [top, guide_row] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);
    let left = [
        Span::styled("devsetup", bold(Tone::Install)),
        Span::raw("  "),
    ]
    .into_iter()
    .chain(context);
    frame.render_widget(Paragraph::new(Line::from(left.collect::<Vec<_>>())), top);
    frame.render_widget(
        Paragraph::new(stepper(app.stage())).alignment(Alignment::Right),
        top,
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("→ ", fg(Tone::Install)),
            Span::raw(guide(app)),
        ])),
        guide_row,
    );
}

/// Host platform and run mode, the start of every header.
pub fn platform_context(app: &App) -> Vec<Span<'static>> {
    let platform = app.plan().platform().unwrap_or("…").to_string();
    let mode = match app.options().mode() {
        RunMode::DryRun => "dry run",
        RunMode::Apply => "apply",
    };
    vec![
        Span::raw(platform),
        Span::styled(format!("  ·  {mode}"), dim()),
    ]
}

fn stepper(current: Stage) -> Line<'static> {
    let spans = Stage::ALL.iter().enumerate().flat_map(|(index, stage)| {
        let separator = if index == 0 { "" } else { " › " };
        let style = if *stage == current {
            Style::new().fg(BG).bg(ACCENT).add_modifier(Modifier::BOLD)
        } else {
            dim()
        };
        [
            Span::styled(separator, dim()),
            Span::styled(format!(" {} ", stage.name()), style),
        ]
    });
    Line::from(spans.collect::<Vec<_>>())
}

/// One sentence telling the user what happens now and what to do next.
fn guide(app: &App) -> String {
    let welcome = match app.session() {
        Session::Resumed => "Welcome back after the restart. ",
        Session::New => "",
    };
    let failures = match app.screen() {
        Screen::Summary(summary) => summary.run().count(&[Tone::Fail]),
        Screen::Plan | Screen::Detail { .. } | Screen::Run { .. } => 0,
    };
    match app.stage() {
        Stage::Check => format!("{welcome}Checking what is installed with a dry run; nothing changes yet."),
        Stage::Choose => format!("{welcome}Untick what you don't want, then press Enter to install."),
        Stage::Install => "Installing. Each step reports here as it runs; c cancels after the current step.".into(),
        Stage::Restart => "Windows needs a restart to finish installing WSL. devsetup opens again after you sign in.".into(),
        Stage::Done if failures > 0 => format!("Finished with {failures} failure(s). r reruns the failed steps."),
        Stage::Done => "Finished. b goes back to the plan, q quits.".into(),
    }
}

/// The key legend at the bottom; `primary` is the main action, drawn right-aligned.
pub fn keybar(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    keys: &[(&str, &str)],
    primary: Option<(&str, String)>,
) {
    let legend: Vec<Span> = keys
        .iter()
        .flat_map(|(key, label)| [key_chip(key), Span::styled(format!(" {label}  "), dim())])
        .collect();
    frame.render_widget(Paragraph::new(Line::from(legend)), area);
    let right = match (app.message(), primary) {
        (Some(message), _) => Line::from(Span::styled(message.to_string(), fg(Tone::Update))),
        (None, Some((key, label))) => Line::from(vec![
            key_chip(key),
            Span::styled(format!(" {label}"), bold(Tone::Install)),
        ]),
        (None, None) => Line::default(),
    };
    frame.render_widget(Paragraph::new(right).alignment(Alignment::Right), area);
}

fn key_chip(key: &str) -> Span<'static> {
    Span::styled(format!(" {key} "), Style::new().fg(BG).bg(ACCENT))
}

/// Minutes and seconds.
pub fn format_elapsed(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
