use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::output::Record;
use crate::runner::StepInfo;
use crate::setup::{Plan, StepReport, Tone};
use crate::tui::app::App;
use crate::tui::views::common::{self, PaneStyle, bold, cell, dim, fg};

const TOOL_WIDTH: usize = 22;
const STATUS_WIDTH: usize = 14;
const VERSION_WIDTH: usize = 14;
const MAX_RECORD_ROWS: u16 = 12;

/// The results and the transcript of the selected step, the latter from `first_line` on.
/// Returns how far the transcript scrolls.
pub fn draw(frame: &mut Frame, app: &App, first_line: usize) -> usize {
    let Some(step) = app.cursor_step() else {
        return 0;
    };
    let plan = app.plan();
    let records = plan.report(step).map_or(0, |report| report.records().len()) as u16;
    let [header, results, transcript, keys] = Layout::vertical([
        Constraint::Length(common::HEADER_HEIGHT),
        Constraint::Length(records.clamp(1, MAX_RECORD_ROWS) + 3),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .spacing(1)
    .areas(frame.area());

    let context = common::platform_context(app)
        .into_iter()
        .chain([Span::styled(format!("  ›  {}", step.id()), dim())])
        .collect();
    common::header(frame, header, app, context);
    draw_results(frame, results, plan, step);
    let scroll_end = draw_transcript(frame, transcript, plan.report(step), first_line);
    common::keybar(
        frame,
        keys,
        app,
        &[
            ("↑↓", "scroll"),
            ("pgup/pgdn", "page"),
            ("esc", "back to plan"),
        ],
        None,
    );
    scroll_end
}

fn draw_results(frame: &mut Frame, area: Rect, plan: &Plan, step: &StepInfo) {
    let header = record_header();
    let rows = plan
        .report(step)
        .into_iter()
        .flat_map(|report| report.records().iter())
        .map(record_row);
    let lines: Vec<Line> = std::iter::once(header).chain(rows).collect();
    frame.render_widget(
        Paragraph::new(lines).block(common::pane(step.label().to_string(), PaneStyle::Quiet)),
        area,
    );
}

pub fn record_header() -> Line<'static> {
    let text = format!(
        "{}{}{}notes",
        cell("tool", TOOL_WIDTH),
        cell("status", STATUS_WIDTH),
        cell("version", VERSION_WIDTH)
    );
    Line::from(Span::styled(text, bold(Tone::Dim)))
}

pub fn record_row(record: &Record) -> Line<'static> {
    Line::from(vec![
        Span::raw(cell(record.tool(), TOOL_WIDTH)),
        Span::styled(
            cell(record.status().label(), STATUS_WIDTH),
            fg(record.tone()),
        ),
        Span::raw(cell(record.shown_version(), VERSION_WIDTH)),
        Span::styled(record.note().to_string(), dim()),
    ])
}

fn draw_transcript(
    frame: &mut Frame,
    area: Rect,
    report: Option<&StepReport>,
    first_line: usize,
) -> usize {
    let lines: Vec<Line> = report
        .into_iter()
        .flat_map(|report| report.lines())
        .map(common::output_line)
        .collect();
    let height = common::inner_height(area);
    let scroll_end = common::last_start(lines.len(), height);
    let visible = common::window(lines, height, Some(first_line));
    frame.render_widget(
        Paragraph::new(visible).block(common::pane(
            "Dry-run transcript".into(),
            PaneStyle::Focused,
        )),
        area,
    );
    scroll_end
}
