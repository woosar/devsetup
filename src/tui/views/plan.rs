use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::options::{RunMode, Track};
use crate::runner::StepInfo;
use crate::setup::{
    CheckState, Freshness, OptionValue, Plan, RunOption, StepChoice, StepRow, Switch, Tone,
};
use crate::tui::app::{App, Focus};
use crate::tui::views::common::{self, PaneStyle, RowStyle, bold, cell, dim, fg};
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
    common::platform_context(app)
        .into_iter()
        .chain([check_status(app)])
        .collect()
}

/// Whether the plan shows what a check found, and what to do if not.
fn check_status(app: &App) -> Span<'static> {
    let plan = app.plan();
    match (plan.freshness(), plan.check()) {
        (Freshness::OptionsChanged, _) => {
            Span::styled("  ·  options changed — r checks again", fg(Tone::Update))
        }
        (Freshness::Current, CheckState::Checking) => Span::styled(
            format!("  ·  {} checking (dry run)", common::spinner(app.tick())),
            fg(Tone::Running),
        ),
        (Freshness::Current, CheckState::NotChecked) => {
            Span::styled("  ·  not checked — r checks", fg(Tone::Update))
        }
        (Freshness::Current, CheckState::Failed(_)) => {
            Span::styled("  ·  check failed — r checks again", fg(Tone::Fail))
        }
        (Freshness::Current, CheckState::Done) => Span::styled("  ·  check up to date", dim()),
    }
}

// steps

fn draw_steps(frame: &mut Frame, area: Rect, app: &App) {
    let plan = app.plan();
    // Only the pane the keys work in shows its cursor.
    let (pane_style, cursor) = match app.focus() {
        Focus::Steps => (PaneStyle::Focused, Some(app.step_cursor())),
        Focus::Options | Focus::Editing(_) => (PaneStyle::Quiet, None),
    };
    let problem = match plan.check() {
        CheckState::Failed(err) => Some(Line::from(Span::styled(
            format!("check failed: {}", err.lines().next().unwrap_or_default()),
            fg(Tone::Fail),
        ))),
        CheckState::NotChecked | CheckState::Checking | CheckState::Done => None,
    };
    let rows = plan
        .steps()
        .iter()
        .enumerate()
        .map(|(index, step)| step_row(plan, step, RowStyle::at(index, cursor)));
    let lines: Vec<Line> = std::iter::once(column_header())
        .chain(problem.clone())
        .chain(rows)
        .collect();
    let cursor_line = app.step_cursor() + 1 + usize::from(problem.is_some());

    let block = common::pane(
        format!(
            "Steps · {} of {} selected",
            plan.selected().len(),
            plan.steps().len()
        ),
        pane_style,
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

fn step_row(plan: &Plan, step: &StepInfo, style: RowStyle) -> Line<'static> {
    let row = plan.row(step);
    let (checkbox, checkbox_style, text_style) = match plan.choice(step) {
        StepChoice::Off => ("[-]", dim(), dim()),
        StepChoice::Selected => ("[x]", fg(Tone::Install), Style::new()),
        StepChoice::Deselected => ("[ ]", dim(), dim()),
    };
    Line::from(vec![
        Span::styled(format!("{checkbox} "), checkbox_style),
        Span::styled(step.id().id(), text_style),
        Span::styled(
            cell(
                prerelease_mark(plan, step),
                ID_WIDTH.saturating_sub(step.id().id().chars().count()),
            ),
            fg(Tone::Update),
        ),
        Span::styled(cell(row.installed(), VERSION_WIDTH), dim()),
        Span::styled(cell(row.latest(), VERSION_WIDTH), text_style),
        Span::styled(action(plan, step, &row), fg(row.tone())),
    ])
    .style(style.style())
}

/// What the row says about the step, with the key that checks it if no check has run.
fn action(plan: &Plan, step: &StepInfo, row: &StepRow) -> String {
    let waits_for_check =
        *plan.check() == CheckState::NotChecked && plan.choice(step) == StepChoice::Selected;
    if waits_for_check {
        format!("{} — r checks", row.action())
    } else {
        row.action().to_string()
    }
}

fn prerelease_mark(plan: &Plan, step: &StepInfo) -> &'static str {
    match plan.track(step) {
        Track::Prerelease => PRERELEASE_MARK,
        Track::Stable => "",
    }
}

fn totals(plan: &Plan) -> Line<'static> {
    let parts = [
        (Tone::Update, "to update"),
        (Tone::Install, "to install"),
        (Tone::Ok, "current"),
        (Tone::Fail, "errors"),
    ];
    let spans = parts
        .iter()
        .map(|(tone, label)| (plan.count(*tone), tone, label))
        .filter(|(count, ..)| *count > 0)
        .map(|(count, tone, label)| Span::styled(format!(" {count} {label} "), fg(*tone)));
    Line::from(spans.collect::<Vec<_>>())
}

// detail

fn draw_detail(frame: &mut Frame, area: Rect, app: &App) {
    let Some(step) = app.cursor_step() else {
        frame.render_widget(
            Paragraph::new("").block(common::pane("Details".into(), PaneStyle::Quiet)),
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
        let (track, tone) = match app.plan().track(step) {
            Track::Prerelease => ("prerelease (RC / preview)", Tone::Update),
            Track::Stable => ("latest stable", Tone::Plain),
        };
        lines.push(Line::from(vec![
            Span::styled("track: ", dim()),
            Span::styled(track, fg(tone)),
            Span::styled("   p switches", dim()),
        ]));
    }
    lines.push(Line::default());
    let report = app.plan().report(step);
    lines.extend(
        report
            .iter()
            .flat_map(|report| report.records().iter().take(MAX_DETAIL_RECORDS))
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
        Paragraph::new(lines).block(common::pane(
            format!("Details · {}", step.id()),
            PaneStyle::Quiet,
        )),
        area,
    );
}

// options

fn draw_options(frame: &mut Frame, area: Rect, app: &App) {
    let (pane_style, cursor, draft) = match app.focus() {
        Focus::Steps => (PaneStyle::Quiet, None, None),
        Focus::Options => (PaneStyle::Focused, Some(app.option_cursor()), None),
        Focus::Editing(text) => (PaneStyle::Focused, Some(app.option_cursor()), Some(text)),
    };
    let lines: Vec<Line> = app
        .options()
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let style = RowStyle::at(index, cursor);
            let line = match (style, draft) {
                (RowStyle::Cursor, Some(text)) => {
                    value_row(option.label(), format!("{text}█"), Tone::Update)
                }
                (RowStyle::Cursor | RowStyle::Normal, _) => option_row(option),
            };
            line.style(style.style())
        })
        .collect();
    let visible = common::scrolled(lines, app.option_cursor(), common::inner_height(area));
    frame.render_widget(
        Paragraph::new(visible).block(common::pane("Options".into(), pane_style)),
        area,
    );
}

fn option_row(option: &RunOption) -> Line<'static> {
    let text = match option.value() {
        OptionValue::Flag { now, .. } => return flag_row(option.label(), *now),
        OptionValue::Text { now, .. } if now.is_empty() => "(default)".into(),
        OptionValue::Text { now, .. } => format!("‹ {now} ›"),
        OptionValue::Choice { now, .. } => format!("‹ {now} ›"),
    };
    value_row(option.label(), text, Tone::Plain)
}

fn flag_row(label: &str, switch: Switch) -> Line<'static> {
    let (mark, tone) = match switch {
        Switch::On => ("[x]", Tone::Install),
        Switch::Off => ("[ ]", Tone::Dim),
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

// command and keys

fn draw_command(frame: &mut Frame, area: Rect, app: &App) {
    let command = format!("devsetup {}", app.plan_args().join(" "));
    let line = Line::from(vec![
        Span::styled("$ ", dim()),
        Span::styled(command.trim_end().to_string(), fg(Tone::Install)),
    ]);
    frame.render_widget(
        Paragraph::new(line).block(common::pane(
            "Same run from the command line".into(),
            PaneStyle::Quiet,
        )),
        area,
    );
}

fn draw_keys(frame: &mut Frame, area: Rect, app: &App) {
    let keys: &[(&str, &str)] = match app.focus() {
        Focus::Editing(_) => &[("type", "value"), ("enter", "save"), ("esc", "cancel")],
        Focus::Steps => &[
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
        Focus::Options => &[
            ("↑↓", "move"),
            ("space", "change"),
            ("tab", "steps"),
            ("d", "dry run"),
            ("r", "check"),
            ("q", "quit"),
        ],
    };
    let verb = match app.options().mode() {
        RunMode::DryRun => "dry-run",
        RunMode::Apply => "run",
    };
    let primary = (*app.focus() == Focus::Steps).then(|| {
        (
            "enter",
            format!("{verb} {} steps", app.plan().selected().len()),
        )
    });
    common::keybar(frame, area, app, keys, primary);
}
