use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Gauge, Paragraph};

use crate::setup::{ActiveRun, StepReport, StepState, Tone};
use crate::tui::app::{App, LogRange, LogView};
use crate::tui::tone::{ACCENT, BORDER, SELECTED_BG, ToneColor};
use crate::tui::views::common::{self, PaneStyle, bold, cell, dim, fg};

const STEPS_WIDTH: u16 = 48;
const NAME_WIDTH: usize = 18;

/// Returns how far the log scrolls.
pub fn draw(frame: &mut Frame, app: &App, run: &ActiveRun, log: &LogView) -> usize {
    let [header, progress, body, keys] = Layout::vertical([
        Constraint::Length(common::HEADER_HEIGHT),
        Constraint::Length(3),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .spacing(1)
    .areas(frame.area());
    let [steps, log_area] =
        Layout::horizontal([Constraint::Length(STEPS_WIDTH), Constraint::Fill(1)])
            .spacing(1)
            .areas(body);

    common::header(frame, header, app, common::platform_context(app));
    draw_progress(frame, progress, run);
    draw_steps(frame, steps, run, app.tick());
    let scroll_end = draw_log(frame, log_area, run, log);
    common::keybar(
        frame,
        keys,
        app,
        &[
            ("↑↓", "scroll"),
            ("f", "follow"),
            ("tab", "this step / all"),
        ],
        Some(("c", "cancel after this step".into())),
    );
    scroll_end
}

fn draw_progress(frame: &mut Frame, area: Rect, run: &ActiveRun) {
    let (done, total) = (run.done_count(), run.step_count());
    let ratio = if total == 0 {
        0.0
    } else {
        done as f64 / total as f64
    };
    let current = run
        .current()
        .map(|report| format!(" · {}", report.label()))
        .unwrap_or_default();
    let label = format!(
        "{done}/{total} steps{current} · {}",
        common::format_elapsed(run.elapsed())
    );
    let gauge = Gauge::default()
        .block(common::pane("Progress".into(), PaneStyle::Quiet))
        .gauge_style(Style::new().fg(ACCENT).bg(BORDER))
        .ratio(ratio.clamp(0.0, 1.0))
        .label(Span::styled(
            label,
            Style::new().fg(Tone::Plain.color()).bg(BORDER),
        ));
    frame.render_widget(gauge, area);
}

fn draw_steps(frame: &mut Frame, area: Rect, run: &ActiveRun, tick: usize) {
    let lines: Vec<Line> = (0..run.step_count())
        .map(|index| step_line(run, index, tick))
        .collect();
    let (done, total) = (run.done_count(), run.step_count());
    let running = usize::from(run.current().is_some());
    let footer = Line::from(Span::styled(
        format!(
            " {done} done · {running} running · {} queued ",
            total.saturating_sub(done + running)
        ),
        dim(),
    ));
    frame.render_widget(
        Paragraph::new(lines)
            .block(common::pane("Steps".into(), PaneStyle::Quiet).title_bottom(footer)),
        area,
    );
}

fn step_line(run: &ActiveRun, index: usize, tick: usize) -> Line<'static> {
    let state = run.step_state(index);
    let report = run.reports().get(index);
    let (icon, tone) = match state {
        StepState::Done => ("✓", Tone::Ok),
        StepState::Failed => ("✗", Tone::Fail),
        StepState::Running => (common::spinner(tick), Tone::Running),
        StepState::Queued => ("·", Tone::Dim),
    };
    let status = match (state, report) {
        (StepState::Running, Some(report)) => last_line(report),
        (StepState::Done | StepState::Failed, Some(report)) => report.row().action().to_string(),
        (StepState::Queued, _) | (_, None) => "queued".into(),
    };
    let row_style = if state == StepState::Running {
        Style::new().bg(SELECTED_BG)
    } else {
        Style::new()
    };
    let name_style = if state == StepState::Queued {
        dim()
    } else {
        Style::new()
    };
    Line::from(vec![
        Span::styled(format!("{icon} "), fg(tone)),
        Span::styled(cell(run.step_name(index), NAME_WIDTH), name_style),
        Span::styled(status, fg(tone)),
    ])
    .style(row_style)
}

fn last_line(report: &StepReport) -> String {
    report
        .lines()
        .last()
        .map_or("starting…", |line| line.text())
        .to_string()
}

fn draw_log(frame: &mut Frame, area: Rect, run: &ActiveRun, log: &LogView) -> usize {
    let (title, lines) = match log.range() {
        LogRange::AllSteps => ("Log · all steps".to_string(), whole_log(run)),
        LogRange::CurrentStep => step_log(run),
    };
    let first_line = log.first_line();
    let mode = match first_line {
        None => "following",
        Some(_) => "scrolled — f follows",
    };
    let height = common::inner_height(area);
    let scroll_end = common::last_start(lines.len(), height);
    let visible = common::window(lines, height, first_line);
    frame.render_widget(
        Paragraph::new(visible).block(common::pane(
            format!("{title} · {mode}"),
            PaneStyle::Focused,
        )),
        area,
    );
    scroll_end
}

fn step_log(run: &ActiveRun) -> (String, Vec<Line<'static>>) {
    let Some(report) = run.current() else {
        return (
            "Log".into(),
            vec![Line::from(Span::styled("starting…", dim()))],
        );
    };
    (
        format!("Log · {}", report.label()),
        report.lines().iter().map(common::output_line).collect(),
    )
}

fn whole_log(run: &ActiveRun) -> Vec<Line<'static>> {
    run.reports()
        .iter()
        .flat_map(|report| {
            let title = Line::from(Span::styled(
                format!("── {}", report.label()),
                bold(Tone::Install),
            ));
            std::iter::once(title).chain(report.lines().iter().map(common::output_line))
        })
        .collect()
}
