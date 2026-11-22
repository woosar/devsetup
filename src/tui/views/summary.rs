use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Padding, Paragraph, Wrap};

use crate::data_structures::LineKind;
use crate::tui::data_structures::tone::{ACCENT, BG, FAILED_BG, SELECTED_BG};
use crate::tui::data_structures::{App, RunState, SummaryRow, Tone};
use crate::tui::views::common::{self, bold, dim, fg};
use crate::tui::views::{detail, run};

const BOTTOM_HEIGHT: u16 = 9;
const NOTES_WIDTH: u16 = 56;

pub fn draw(frame: &mut Frame, app: &App) {
    let Some(state) = &app.run else {
        return;
    };
    let [header, counters, results, bottom, keys] = Layout::vertical([
        Constraint::Length(common::HEADER_HEIGHT),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(BOTTOM_HEIGHT),
        Constraint::Length(1),
    ])
    .spacing(1)
    .areas(frame.area());
    let [selected, notes] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(NOTES_WIDTH)])
            .spacing(1)
            .areas(bottom);

    common::header(frame, header, app, header_context(app, state));
    draw_counters(frame, counters, app, state);
    let rows = app.summary_rows();
    draw_results(frame, results, app, state, &rows);
    draw_selected(frame, selected, rows.get(app.summary_cursor));
    draw_notes(frame, notes, state);
    draw_keys(frame, keys, app, state);
    if app.restart_prompt {
        draw_restart_prompt(frame);
    }
}

const PROMPT_WIDTH: u16 = 72;
const PROMPT_HEIGHT: u16 = 8;

/// A dialog over the summary: WSL only works after Windows restarts.
fn draw_restart_prompt(frame: &mut Frame) {
    let [column] = Layout::horizontal([Constraint::Length(PROMPT_WIDTH)])
        .flex(Flex::Center)
        .areas(frame.area());
    let [area] = Layout::vertical([Constraint::Length(PROMPT_HEIGHT)])
        .flex(Flex::Center)
        .areas(column);
    let lines = vec![
        Line::raw("WSL is installed but only starts working after Windows restarts."),
        Line::default(),
        Line::raw("Restart now and devsetup opens again after you sign in and checks"),
        Line::raw("that everything is in place. No distro is installed or started."),
        Line::default(),
        Line::from(vec![
            Span::styled(" enter ", Style::new().fg(BG).bg(ACCENT)),
            Span::styled(" restart in 15 s    ", bold(Tone::Install)),
            Span::styled(" l ", Style::new().fg(BG).bg(ACCENT)),
            Span::styled(" later, I'll restart myself", dim()),
        ]),
    ];
    frame.render_widget(Clear, area);
    let block = common::pane("Restart needed".into(), true).style(Style::new().bg(BG));
    frame.render_widget(
        Paragraph::new(lines).block(block.padding(Padding::horizontal(1))),
        area,
    );
}

fn header_context(app: &App, state: &RunState) -> Vec<Span<'static>> {
    let code_tone = if app.exit_code == 0 {
        Tone::Ok
    } else {
        Tone::Fail
    };
    common::platform_context(app)
        .into_iter()
        .chain([
            Span::styled(
                format!(
                    "  ·  finished in {}  ·  exit code ",
                    run::format_elapsed(state)
                ),
                dim(),
            ),
            Span::styled(app.exit_code.to_string(), bold(code_tone)),
        ])
        .collect()
}

fn draw_counters(frame: &mut Frame, area: Rect, app: &App, state: &RunState) {
    let records = state.tones();
    let count = |tones: &[Tone]| records.iter().filter(|tone| tones.contains(tone)).count();
    let filter = format!("   filter: {}", app.filter.label());
    let spans = vec![
        Span::styled(
            format!(
                "{} changed   ",
                count(&[Tone::Changed, Tone::Update, Tone::Install])
            ),
            bold(Tone::Ok),
        ),
        Span::styled(
            format!("{} failed   ", count(&[Tone::Fail])),
            bold(Tone::Fail),
        ),
        Span::raw(format!("{} up to date   ", count(&[Tone::Ok]))),
        Span::styled(format!("{} skipped", count(&[Tone::Dim])), dim()),
        Span::styled(filter, fg(Tone::Install)),
    ];
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_results(frame: &mut Frame, area: Rect, app: &App, state: &RunState, rows: &[SummaryRow]) {
    let rows = rows
        .iter()
        .enumerate()
        .map(|(index, row)| result_line(row, index == app.summary_cursor));
    let error = state.error().map(|err| {
        Line::from(Span::styled(
            format!("devsetup could not run: {err}"),
            fg(Tone::Fail),
        ))
    });
    let lines: Vec<Line> = std::iter::once(detail::record_header())
        .chain(error)
        .chain(rows)
        .collect();
    let visible = common::scrolled(lines, app.summary_cursor + 1, common::inner_height(area));
    frame.render_widget(
        Paragraph::new(visible).block(common::pane("Results".into(), true)),
        area,
    );
}

fn result_line(row: &SummaryRow, highlighted: bool) -> Line<'static> {
    let background = match (highlighted, row.record.tone()) {
        (true, _) => SELECTED_BG,
        (false, Tone::Fail) => FAILED_BG,
        (false, _) => return detail::record_row(row.record),
    };
    detail::record_row(row.record).style(Style::new().bg(background))
}

fn draw_selected(frame: &mut Frame, area: Rect, row: Option<&SummaryRow>) {
    let Some(row) = row else {
        frame.render_widget(
            Paragraph::new("").block(common::pane("Details".into(), false)),
            area,
        );
        return;
    };
    let record = row.record;
    let mut lines = vec![
        Line::from(vec![
            Span::styled(format!("{} ", record.status.label()), bold(record.tone())),
            Span::raw(record.shown_version().to_string()),
        ]),
        Line::from(Span::styled(format!("step: {}", row.report.label), dim())),
    ];
    lines.extend(
        record
            .detail
            .lines()
            .map(|text| Line::raw(text.to_string())),
    );
    lines.extend(
        row.report
            .lines
            .iter()
            .filter(|line| line.kind == LineKind::Fail)
            .map(common::output_line),
    );
    let tone = if record.tone() == Tone::Fail {
        "failed"
    } else {
        "result"
    };
    let block = common::pane(
        format!("{} · {tone}", record.tool),
        record.tone() == Tone::Fail,
    );
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block),
        area,
    );
}

fn draw_notes(frame: &mut Frame, area: Rect, state: &RunState) {
    let notes = state.notes();
    let hints = notes
        .into_iter()
        .map(|note| Line::from(vec![Span::styled("! ", fg(Tone::Update)), Span::raw(note)]));
    let logs = state
        .log()
        .into_iter()
        .map(|log| Line::from(Span::styled(format!("log: {log}"), dim())));
    let mut lines: Vec<Line> = hints.chain(logs).collect();
    if lines.is_empty() {
        lines.push(Line::from(Span::styled("nothing to follow up", dim())));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(common::pane("Before you go".into(), false)),
        area,
    );
}

fn draw_keys(frame: &mut Frame, area: Rect, app: &App, state: &RunState) {
    if app.restart_prompt {
        return common::keybar(
            frame,
            area,
            app,
            &[("l", "later")],
            Some(("enter", "restart now".into())),
        );
    }
    let mut keys = vec![("↑↓", "select"), ("f", "filter"), ("b", "back to plan")];
    if !state.failed_ids().is_empty() {
        keys.insert(0, ("r", "rerun failed"));
    }
    if app.can_open_shell() {
        keys.push(("z", "quit into fresh shell"));
    }
    common::keybar(
        frame,
        area,
        app,
        &keys,
        Some(("q", format!("quit (exit {})", app.exit_code))),
    );
}
