use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Gauge, Paragraph};

use crate::tui::data_structures::tone::{ACCENT, BORDER, SELECTED_BG};
use crate::tui::data_structures::{App, RunState, StepState, Tone};
use crate::tui::views::common::{self, bold, cell, dim, fg};

const STEPS_WIDTH: u16 = 48;
const NAME_WIDTH: usize = 18;

pub fn draw(frame: &mut Frame, app: &App) {
    let Some(run) = &app.run else {
        return;
    };
    let [header, progress, body, keys] = Layout::vertical([
        Constraint::Length(common::HEADER_HEIGHT),
        Constraint::Length(3),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .spacing(1)
    .areas(frame.area());
    let [steps, log] = Layout::horizontal([Constraint::Length(STEPS_WIDTH), Constraint::Fill(1)])
        .spacing(1)
        .areas(body);

    common::header(frame, header, app, common::platform_context(app));
    draw_progress(frame, progress, run);
    draw_steps(frame, steps, run, app.tick);
    draw_log(frame, log, run);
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
}

pub fn format_elapsed(run: &RunState) -> String {
    let seconds = run.elapsed().as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn draw_progress(frame: &mut Frame, area: Rect, run: &RunState) {
    let (done, total) = run.progress();
    let ratio = if total == 0 {
        0.0
    } else {
        done as f64 / total as f64
    };
    let current = run
        .current()
        .filter(|_| run.running())
        .map(|report| format!(" · {}", report.label))
        .unwrap_or_default();
    let label = format!("{done}/{total} steps{current} · {}", format_elapsed(run));
    let gauge = Gauge::default()
        .block(common::pane("Progress".into(), false))
        .gauge_style(Style::new().fg(ACCENT).bg(BORDER))
        .ratio(ratio.clamp(0.0, 1.0))
        .label(Span::styled(
            label,
            Style::new().fg(Tone::Plain.color()).bg(BORDER),
        ));
    frame.render_widget(gauge, area);
}

fn draw_steps(frame: &mut Frame, area: Rect, run: &RunState, tick: usize) {
    let lines: Vec<Line> = (0..run.step_count())
        .map(|index| step_line(run, index, tick))
        .collect();
    let (done, total) = run.progress();
    let running = usize::from(run.running() && run.current().is_some());
    let footer = Line::from(Span::styled(
        format!(
            " {done} done · {running} running · {} queued ",
            total.saturating_sub(done + running)
        ),
        dim(),
    ));
    frame.render_widget(
        Paragraph::new(lines).block(common::pane("Steps".into(), false).title_bottom(footer)),
        area,
    );
}

fn step_line(run: &RunState, index: usize, tick: usize) -> Line<'static> {
    let state = run.step_state(index);
    let report = run.reports.get(index);
    let (icon, tone) = match state {
        StepState::Done => ("✓", Tone::Ok),
        StepState::Failed => ("✗", Tone::Fail),
        StepState::Running => (common::spinner(tick), Tone::Running),
        StepState::Queued => ("·", Tone::Dim),
    };
    let status = match (state, report) {
        (StepState::Running, Some(report)) => report
            .lines
            .last()
            .map_or("starting…".to_string(), |line| line.text.clone()),
        (StepState::Done | StepState::Failed, Some(report)) => report.outcome().action,
        _ => "queued".into(),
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
        Span::styled(cell(&run.step_name(index), NAME_WIDTH), name_style),
        Span::styled(status, fg(tone)),
    ])
    .style(row_style)
}

fn draw_log(frame: &mut Frame, area: Rect, run: &RunState) {
    let (title, lines) = if run.whole_log {
        ("Log · all steps".to_string(), whole_log(run))
    } else {
        step_log(run)
    };
    let mode = if run.follow {
        "following"
    } else {
        "scrolled — f follows"
    };
    let offset = (!run.follow).then_some(run.scroll);
    let visible = common::window(lines, common::inner_height(area), offset);
    frame.render_widget(
        Paragraph::new(visible).block(common::pane(format!("{title} · {mode}"), true)),
        area,
    );
}

fn step_log(run: &RunState) -> (String, Vec<Line<'static>>) {
    let Some(report) = run.current() else {
        return (
            "Log".into(),
            vec![Line::from(Span::styled("starting…", dim()))],
        );
    };
    (
        format!("Log · {}", report.label),
        report.lines.iter().map(common::output_line).collect(),
    )
}

fn whole_log(run: &RunState) -> Vec<Line<'static>> {
    run.reports
        .iter()
        .flat_map(|report| {
            let title = Line::from(Span::styled(
                format!("── {}", report.label),
                bold(Tone::Install),
            ));
            std::iter::once(title).chain(report.lines.iter().map(common::output_line))
        })
        .collect()
}
