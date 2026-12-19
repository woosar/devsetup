use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::runner::StepInfo;
use crate::tui::data_structures::tone::SELECTED_BG;
use crate::tui::data_structures::{
    App, Focus, OptionKind, OptionValue, Plan, SPECS, ScanState, Tone,
};
use crate::tui::views::common::{self, bold, cell, dim, fg};
use crate::tui::views::detail;

const ID_WIDTH: usize = 17;
/// Follows the step id when the step is on its prerelease track.
const PRERELEASE_MARK: &str = " pre";
const VERSION_WIDTH: usize = 13;
const LABEL_WIDTH: usize = 28;
const SIDE_WIDTH: u16 = 60;
const DETAIL_HEIGHT: u16 = 12;
const MAX_DETAIL_RECORDS: usize = 4;
const COMMAND_HEIGHT: u16 = 3;

pub fn draw(frame: &mut Frame, app: &App) {
    let [header, body, command, keys] = Layout::vertical([
        Constraint::Length(common::HEADER_HEIGHT),
        Constraint::Fill(1),
        Constraint::Length(COMMAND_HEIGHT),
        Constraint::Length(1),
    ])
    .spacing(1)
    .areas(frame.area());
    let [steps, side] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(SIDE_WIDTH)])
        .spacing(1)
        .areas(body);
    let [detail, options] =
        Layout::vertical([Constraint::Length(DETAIL_HEIGHT), Constraint::Fill(1)])
            .spacing(1)
            .areas(side);

    common::header(frame, header, app, header_context(app));
    draw_steps(frame, steps, app);
    draw_detail(frame, detail, app);
    draw_options(frame, options, app);
    draw_command(frame, command, app);
    draw_keys(frame, keys, app);
}

fn header_context(app: &App) -> Vec<Span<'static>> {
    let status = match (app.scan_stale, &app.plan.scan) {
        (true, _) => Span::styled("  ·  options changed — r checks again", fg(Tone::Update)),
        (false, ScanState::Scanning) => Span::styled(
            format!("  ·  {} checking (dry run)", common::spinner(app.tick)),
            fg(Tone::Running),
        ),
        (false, ScanState::Idle) => Span::styled("  ·  not checked — r checks", fg(Tone::Update)),
        (false, ScanState::Ready | ScanState::Failed(_)) => {
            Span::styled("  ·  check up to date", dim())
        }
    };
    common::platform_context(app)
        .into_iter()
        .chain([status])
        .collect()
}

// steps

fn draw_steps(frame: &mut Frame, area: Rect, app: &App) {
    let focused = app.focus == Focus::Steps;
    let plan = &app.plan;
    let problem = match &plan.scan {
        ScanState::Failed(err) => Some(Line::from(Span::styled(
            format!("check failed: {}", err.lines().next().unwrap_or_default()),
            fg(Tone::Fail),
        ))),
        _ => None,
    };
    let rows = plan
        .steps()
        .iter()
        .enumerate()
        .map(|(index, step)| step_row(plan, step, focused && index == app.step_cursor));
    let lines: Vec<Line> = std::iter::once(column_header())
        .chain(problem.clone())
        .chain(rows)
        .collect();
    let cursor_line = app.step_cursor + 1 + usize::from(problem.is_some());

    let block = common::pane(
        format!("Steps · {} selected", selected_count(plan)),
        focused,
    )
    .title_bottom(totals(plan));
    let visible = common::scrolled(lines, cursor_line, common::inner_height(area));
    frame.render_widget(Paragraph::new(visible).block(block), area);
}

fn column_header() -> Line<'static> {
    let text = format!(
        "    {}{}{}action",
        cell("id", ID_WIDTH),
        cell("installed", VERSION_WIDTH),
        cell("latest", VERSION_WIDTH)
    );
    Line::from(Span::styled(text, bold(Tone::Dim)))
}

fn step_row(plan: &Plan, step: &StepInfo, highlighted: bool) -> Line<'static> {
    let selected = plan.selected(step);
    let outcome = plan.outcome(step);
    let checkbox = match (step.runs(), selected) {
        (false, _) => "[-]",
        (true, true) => "[x]",
        (true, false) => "[ ]",
    };
    let row_style = if highlighted {
        Style::new().bg(SELECTED_BG)
    } else {
        Style::new()
    };
    let text_style = if selected { Style::new() } else { dim() };
    Line::from(vec![
        Span::styled(
            format!("{checkbox} "),
            if selected { fg(Tone::Install) } else { dim() },
        ),
        Span::styled(step.id().id(), text_style),
        Span::styled(
            cell(
                prerelease_mark(plan, step),
                ID_WIDTH.saturating_sub(step.id().id().chars().count()),
            ),
            fg(Tone::Update),
        ),
        Span::styled(cell(&outcome.installed, VERSION_WIDTH), dim()),
        Span::styled(cell(&outcome.latest, VERSION_WIDTH), text_style),
        Span::styled(outcome.action, fg(outcome.tone)),
    ])
    .style(row_style)
}

fn prerelease_mark(plan: &Plan, step: &StepInfo) -> &'static str {
    if plan.prerelease(step) {
        PRERELEASE_MARK
    } else {
        ""
    }
}

fn selected_count(plan: &Plan) -> String {
    format!("{} of {}", plan.selected_ids().len(), plan.steps().len())
}

fn totals(plan: &Plan) -> Line<'static> {
    let outcomes: Vec<Tone> = plan
        .steps()
        .iter()
        .filter(|step| plan.selected(step))
        .map(|step| plan.outcome(step).tone)
        .collect();
    let count = |tone: Tone| {
        outcomes
            .iter()
            .filter(|candidate| **candidate == tone)
            .count()
    };
    let parts = [
        (Tone::Update, "to update"),
        (Tone::Install, "to install"),
        (Tone::Ok, "current"),
        (Tone::Fail, "errors"),
    ];
    let spans = parts
        .iter()
        .filter(|(tone, _)| count(*tone) > 0)
        .map(|(tone, label)| Span::styled(format!(" {} {label} ", count(*tone)), fg(*tone)));
    Line::from(spans.collect::<Vec<_>>())
}

// detail

fn draw_detail(frame: &mut Frame, area: Rect, app: &App) {
    let Some(step) = app.cursor_step() else {
        frame.render_widget(
            Paragraph::new("").block(common::pane("Details".into(), false)),
            area,
        );
        return;
    };
    let mut lines = vec![
        Line::from(Span::styled(step.label().to_string(), bold(Tone::Plain))),
        Line::from(Span::styled(
            format!("{}   → for the full transcript", step.id()),
            dim(),
        )),
    ];
    if step.offers_prerelease() {
        let (track, tone) = if app.plan.prerelease(step) {
            ("prerelease (RC / preview)", Tone::Update)
        } else {
            ("latest stable", Tone::Plain)
        };
        lines.push(Line::from(vec![
            Span::styled("track: ", dim()),
            Span::styled(track, fg(tone)),
            Span::styled("   p switches", dim()),
        ]));
    }
    lines.push(Line::default());
    let report = app.plan.report(step);
    lines.extend(
        report
            .iter()
            .flat_map(|report| report.records.iter().take(MAX_DETAIL_RECORDS))
            .map(detail::record_row),
    );
    lines.extend(
        report
            .iter()
            .flat_map(|report| report.actions())
            .map(common::output_line),
    );
    if report.is_none() {
        lines.push(Line::from(Span::styled(
            "no check result for this step yet",
            dim(),
        )));
    }
    frame.render_widget(
        Paragraph::new(lines).block(common::pane(format!("Details · {}", step.id()), false)),
        area,
    );
}

// options

fn draw_options(frame: &mut Frame, area: Rect, app: &App) {
    let focused = app.focus == Focus::Options;
    let lines: Vec<Line> = SPECS
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            option_row(
                app,
                index,
                spec.label,
                focused && index == app.option_cursor,
            )
        })
        .collect();
    let visible = common::scrolled(lines, app.option_cursor, common::inner_height(area));
    frame.render_widget(
        Paragraph::new(visible).block(common::pane("Options".into(), focused)),
        area,
    );
}

fn option_row(app: &App, index: usize, label: &str, highlighted: bool) -> Line<'static> {
    let row_style = if highlighted {
        Style::new().bg(SELECTED_BG)
    } else {
        Style::new()
    };
    let line = match (app.options.value(index), &app.editing) {
        (OptionValue::Flag(on), _) => flag_row(*on, label),
        (OptionValue::Value(_), Some(draft)) if highlighted => {
            value_row(label, format!("{draft}█"), Tone::Update)
        }
        (OptionValue::Value(text), _) => value_row(label, value_text(index, text), Tone::Plain),
    };
    line.style(row_style)
}

fn flag_row(on: bool, label: &str) -> Line<'static> {
    let (mark, tone) = if on {
        ("[x]", Tone::Install)
    } else {
        ("[ ]", Tone::Dim)
    };
    Line::from(vec![
        Span::styled(format!("{mark} "), fg(tone)),
        Span::raw(label.to_string()),
    ])
}

fn value_row(label: &str, value: String, tone: Tone) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("    {}", cell(label, LABEL_WIDTH)), dim()),
        Span::styled(value, fg(tone)),
    ])
}

fn value_text(index: usize, text: &str) -> String {
    match SPECS[index].kind {
        OptionKind::Value { .. } if text.is_empty() => "(default)".into(),
        _ => format!("‹ {text} ›"),
    }
}

// command and keys

fn draw_command(frame: &mut Frame, area: Rect, app: &App) {
    let command = format!("devsetup {}", app.plan_args().join(" "));
    let line = Line::from(vec![
        Span::styled("$ ", dim()),
        Span::styled(command.trim_end().to_string(), fg(Tone::Install)),
    ]);
    frame.render_widget(
        Paragraph::new(line).block(common::pane("Same run from the command line".into(), false)),
        area,
    );
}

fn draw_keys(frame: &mut Frame, area: Rect, app: &App) {
    let keys: &[(&str, &str)] = match (app.focus, app.editing.is_some()) {
        (_, true) => &[("type", "value"), ("enter", "save"), ("esc", "cancel")],
        (Focus::Steps, false) => &[
            ("↑↓", "move"),
            ("space", "toggle"),
            ("a", "all/none"),
            ("p", "stable/prerelease"),
            ("→", "details"),
            ("tab", "options"),
            ("d", "dry run"),
            ("r", "check"),
            ("t", "plain terminal"),
            ("q", "quit"),
        ],
        (Focus::Options, false) => &[
            ("↑↓", "move"),
            ("space", "change"),
            ("tab", "steps"),
            ("d", "dry run"),
            ("r", "check"),
            ("q", "quit"),
        ],
    };
    let verb = if app.options.dry_run() {
        "dry-run"
    } else {
        "run"
    };
    let primary = (app.focus == Focus::Steps).then(|| {
        (
            "enter",
            format!("{verb} {} steps", app.plan.selected_ids().len()),
        )
    });
    common::keybar(frame, area, app, keys, primary);
}
