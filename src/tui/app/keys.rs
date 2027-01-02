use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::setup::{OptionChange, OptionScope};
use crate::step::Step;
use crate::tui::app::cursor::moved;
use crate::tui::app::{App, Effect, Focus, RestartQuestion, RunRequest, Screen};

const ONLY_FLAG: &str = "--only";
const PAGE: usize = 10;

impl App {
    /// Returns what has to happen outside the screen because of the key.
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<Effect> {
        self.message = None;
        match &self.screen {
            Screen::Plan => self.plan_key(key.code),
            Screen::Detail { first_line } => {
                self.screen = detail_key(key.code, *first_line, self.scroll_end);
                None
            }
            Screen::Run { .. } => {
                self.run_key(key.code);
                None
            }
            Screen::Summary(summary) => match summary.restart() {
                RestartQuestion::Open => self.restart_key(key.code),
                RestartQuestion::Settled => self.summary_key(key.code),
            },
        }
    }

    // plan

    fn plan_key(&mut self, code: KeyCode) -> Option<Effect> {
        match self.focus {
            Focus::Steps => self.steps_key(code),
            Focus::Options => self.options_key(code),
            Focus::Editing(_) => {
                self.edit_key(code);
                None
            }
        }
    }

    fn steps_key(&mut self, code: KeyCode) -> Option<Effect> {
        match code {
            KeyCode::Tab | KeyCode::BackTab => self.focus = Focus::Options,
            KeyCode::Up | KeyCode::Char('k') => self.move_step_cursor(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_step_cursor(1),
            KeyCode::Char(' ') => self.toggle_cursor_step(),
            KeyCode::Enter => return self.run_plan(),
            KeyCode::Right | KeyCode::Char('l') => self.open_detail(),
            KeyCode::Char('p') => self.switch_cursor_track(),
            _ => return self.shared_plan_key(code),
        }
        None
    }

    fn options_key(&mut self, code: KeyCode) -> Option<Effect> {
        match code {
            KeyCode::Tab | KeyCode::BackTab => self.focus = Focus::Steps,
            KeyCode::Up | KeyCode::Char('k') => self.move_option_cursor(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_option_cursor(1),
            KeyCode::Char(' ') | KeyCode::Enter => self.change_cursor_option(),
            _ => return self.shared_plan_key(code),
        }
        None
    }

    /// The keys that work on both sides of the plan.
    fn shared_plan_key(&mut self, code: KeyCode) -> Option<Effect> {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => return Some(Effect::Quit),
            KeyCode::Char('a') => self.plan.toggle_all(),
            KeyCode::Char('d') => self.options.toggle_dry_run(),
            KeyCode::Char('r') => return self.check_steps(),
            KeyCode::Char('t') => return self.run_plain(),
            _ => {}
        }
        None
    }

    fn move_step_cursor(&mut self, delta: isize) {
        self.step_cursor = moved(self.step_cursor, delta, self.plan.steps().len());
    }

    fn move_option_cursor(&mut self, delta: isize) {
        self.option_cursor = moved(self.option_cursor, delta, self.options.len());
    }

    fn toggle_cursor_step(&mut self) {
        if let Some(id) = self.cursor_step().map(|step| step.id()) {
            self.plan.toggle(id);
        }
    }

    fn switch_cursor_track(&mut self) {
        let Some(step) = self.cursor_step().cloned() else {
            return;
        };
        if self.plan.switch_track(&step).is_none() {
            self.message = Some(format!("{} has no prerelease track", step.id()));
        }
    }

    fn open_detail(&mut self) {
        if self.cursor_step().is_some() {
            self.screen = Screen::Detail { first_line: 0 };
        }
    }

    fn change_cursor_option(&mut self) {
        let Some(option) = self.options.get_mut(self.option_cursor) else {
            return;
        };
        match option.change() {
            OptionChange::Changed(scope) => self.option_changed(scope),
            OptionChange::NeedsText(text) => self.focus = Focus::Editing(text),
        }
    }

    fn option_changed(&mut self, scope: OptionScope) {
        match scope {
            OptionScope::CheckAndRun => self.plan.options_changed(),
            OptionScope::RunOnly => {}
        }
    }

    fn edit_key(&mut self, code: KeyCode) {
        let Focus::Editing(text) = &mut self.focus else {
            return;
        };
        match code {
            KeyCode::Char(character) => text.push(character),
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Enter => self.commit_edit(),
            KeyCode::Esc => self.focus = Focus::Options,
            _ => {}
        }
    }

    /// Takes over the typed text. If it is wrong, the field stays open and says why.
    fn commit_edit(&mut self) {
        let Focus::Editing(text) = &self.focus else {
            return;
        };
        let Some(option) = self.options.get_mut(self.option_cursor) else {
            return;
        };
        match option.set_text(text.trim()) {
            Ok(()) => {
                let scope = option.scope();
                self.focus = Focus::Options;
                self.option_changed(scope);
            }
            Err(reason) => self.message = Some(reason),
        }
    }

    fn run_plan(&mut self) -> Option<Effect> {
        if self.waits_for_check() {
            return None;
        }
        self.request_run(RunRequest::new(self.plan_args(), self.plan.selected()))
    }

    fn run_plain(&mut self) -> Option<Effect> {
        if self.waits_for_check() {
            return None;
        }
        Some(Effect::RunPlain(self.plan_args()))
    }

    /// A run changes what a check looks at, so it has to wait. Says so if that is the case.
    fn waits_for_check(&mut self) -> bool {
        let is_checking = self.plan.is_checking();
        if is_checking {
            self.message = Some("wait until the check finishes".into());
        }
        is_checking
    }

    // run

    fn run_key(&mut self, code: KeyCode) {
        let end = self.scroll_end;
        let Screen::Run { run, log } = &mut self.screen else {
            return;
        };
        match code {
            KeyCode::Up | KeyCode::Char('k') => log.scroll_by(-1, end),
            KeyCode::Down | KeyCode::Char('j') => log.scroll_by(1, end),
            KeyCode::PageUp => log.scroll_by(-(PAGE as isize), end),
            KeyCode::PageDown => log.scroll_by(PAGE as isize, end),
            KeyCode::Char('f') => log.toggle_following(),
            KeyCode::Tab => log.toggle_range(),
            KeyCode::Char('c') => {
                run.cancel();
                self.message = Some("cancelling after the current step".into());
            }
            KeyCode::Char('q') => self.message = Some("a run is in progress — c cancels it".into()),
            _ => {}
        }
    }

    // summary

    fn summary_key(&mut self, code: KeyCode) -> Option<Effect> {
        let Screen::Summary(summary) = &mut self.screen else {
            return None;
        };
        match code {
            KeyCode::Char('q') | KeyCode::Esc => return Some(Effect::Quit),
            KeyCode::Up | KeyCode::Char('k') => summary.move_cursor(-1),
            KeyCode::Down | KeyCode::Char('j') => summary.move_cursor(1),
            KeyCode::Char('f') => summary.next_filter(),
            KeyCode::Char('r') => {
                let failed = summary.run().failed_steps();
                return self.rerun(failed);
            }
            KeyCode::Char('b') => {
                self.screen = Screen::Plan;
                self.mark_unchecked();
            }
            KeyCode::Char('z') if summary.offers_shell() => return Some(Effect::OpenShell),
            _ => {}
        }
        None
    }

    fn rerun(&mut self, steps: Vec<Step>) -> Option<Effect> {
        let only = vec![ONLY_FLAG.into(), Step::join_ids(&steps, ",")];
        self.request_run(RunRequest::new([self.run_args(), only].concat(), steps))
    }

    fn restart_key(&mut self, code: KeyCode) -> Option<Effect> {
        let Screen::Summary(summary) = &mut self.screen else {
            return None;
        };
        match code {
            KeyCode::Enter => return Some(Effect::Restart),
            KeyCode::Char('l') | KeyCode::Esc => {
                summary.settle_restart();
                self.message = Some("restart Windows before you use WSL".into());
            }
            _ => {}
        }
        None
    }
}

/// The transcript scrolls from `first_line` on, at most to `end`.
#[must_use]
fn detail_key(code: KeyCode, first_line: usize, end: usize) -> Screen {
    let first_line = match code {
        KeyCode::Esc | KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('q') => {
            return Screen::Plan;
        }
        KeyCode::Up | KeyCode::Char('k') => first_line.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => first_line + 1,
        KeyCode::PageUp => first_line.saturating_sub(PAGE),
        KeyCode::PageDown => first_line + PAGE,
        _ => first_line,
    };
    Screen::Detail {
        first_line: first_line.min(end),
    }
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::KeyModifiers;

    use super::*;
    use crate::output::{Event, Record, Status};
    use crate::restart::Session;
    use crate::runner::{CancelToken, Listing, Outcome};
    use crate::tui::app::{AppEvent, CheckId, CheckScope};

    fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    /// Asks for the steps and answers with the sample listing.
    fn listed_app() -> App {
        let mut app = App::new(Session::New, None);
        let Effect::Check(request) = app.list_steps() else {
            panic!("steps are listed by a check")
        };
        assert_eq!(request.scope(), CheckScope::ListOnly);
        app.apply(AppEvent::Listed {
            id: request.id(),
            result: Ok(Listing::sample()),
        });
        app
    }

    /// Starts a check and returns its id.
    fn check(app: &mut App) -> CheckId {
        match press(app, KeyCode::Char('r')) {
            Some(Effect::Check(request)) => request.id(),
            other => panic!("expected a check, got {other:?}"),
        }
    }

    fn run_args(effect: Option<Effect>) -> (Vec<String>, CancelToken) {
        match effect {
            Some(Effect::Run { args, cancel }) => (args, cancel),
            other => panic!("expected a run, got {other:?}"),
        }
    }

    /// A dry run that ended with a failed and a current step. It needs no password on Linux.
    fn finished_app() -> App {
        let mut app = listed_app();
        press(&mut app, KeyCode::Char('d'));
        run_args(press(&mut app, KeyCode::Enter));
        for (id, status) in [(Step::Git, Status::Failed), (Step::Rust, Status::UpToDate)] {
            app.apply(AppEvent::Run(Event::Step {
                id,
                label: id.to_string(),
                total: 2,
            }));
            let record = Record::new(id.id(), status, "", "");
            app.apply(AppEvent::Run(Event::Record(record)));
        }
        app.apply(AppEvent::RunDone(Ok(Outcome::new(1, None))));
        app
    }

    #[test]
    fn choices_on_the_plan_end_up_in_the_run() {
        let mut app = listed_app();
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Char('p'));
        press(&mut app, KeyCode::Char('d'));
        let (args, _) = run_args(press(&mut app, KeyCode::Enter));
        assert_eq!(args, ["--dry-run", "--prerelease", "rust", "--skip", "git"]);
        assert!(matches!(app.screen(), Screen::Run { .. }));
    }

    #[test]
    fn nothing_selected_means_nothing_to_run() {
        let mut app = listed_app();
        press(&mut app, KeyCode::Char('a'));
        assert!(press(&mut app, KeyCode::Enter).is_none());
        assert_eq!(app.message(), Some("nothing to run"));
        assert!(matches!(app.screen(), Screen::Plan));
    }

    #[test]
    fn a_run_waits_for_the_check() {
        let mut app = listed_app();
        let id = check(&mut app);
        for code in [KeyCode::Enter, KeyCode::Char('t'), KeyCode::Char('r')] {
            assert!(press(&mut app, code).is_none());
            assert!(
                app.message()
                    .is_some_and(|text| text.starts_with("wait until"))
            );
        }
        let result = Ok(Outcome::new(0, None));
        app.apply(AppEvent::Checked { id, result });
        press(&mut app, KeyCode::Char('d'));
        run_args(press(&mut app, KeyCode::Enter));
    }

    #[test]
    fn late_answers_of_an_earlier_check_are_ignored() {
        let mut app = listed_app();
        let id = check(&mut app);
        let late = CheckId::default();
        app.apply(AppEvent::Checked {
            id: late,
            result: Err("outdated".into()),
        });
        assert!(app.plan().is_checking());
        app.apply(AppEvent::Checked {
            id,
            result: Ok(Outcome::new(0, None)),
        });
        assert!(!app.plan().is_checking());
    }

    #[test]
    fn a_wrong_value_keeps_the_field_open() {
        let mut app = listed_app();
        press(&mut app, KeyCode::Tab);
        (0..9).for_each(|_| drop(press(&mut app, KeyCode::Down)));
        press(&mut app, KeyCode::Enter);
        (0..6).for_each(|_| drop(press(&mut app, KeyCode::Backspace)));
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(*app.focus(), Focus::Editing("2".into()));
        assert!(app.message().is_some_and(|text| text.contains("'lts'")));
        assert!(app.plan_args().is_empty());

        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.message(), None);
        "lts"
            .chars()
            .for_each(|character| drop(press(&mut app, KeyCode::Char(character))));
        press(&mut app, KeyCode::Enter);
        assert_eq!(*app.focus(), Focus::Options);
        assert_eq!(app.plan_args(), ["--node-version", "lts"]);
    }

    #[test]
    fn c_cancels_the_run_and_q_does_not_quit_it() {
        let mut app = listed_app();
        press(&mut app, KeyCode::Char('d'));
        let (_, cancel) = run_args(press(&mut app, KeyCode::Enter));
        assert!(press(&mut app, KeyCode::Char('q')).is_none());
        assert!(!cancel.is_cancelled());
        press(&mut app, KeyCode::Char('c'));
        assert!(cancel.is_cancelled());
    }

    #[test]
    fn only_failed_steps_run_again() {
        let mut app = finished_app();
        assert_eq!(app.exit_code(), 1);
        let (args, _) = run_args(press(&mut app, KeyCode::Char('r')));
        assert_eq!(args, ["--dry-run", "--only", "git"]);
    }

    #[test]
    fn going_back_to_the_plan_forgets_the_check() {
        let mut app = finished_app();
        press(&mut app, KeyCode::Char('b'));
        assert!(matches!(app.screen(), Screen::Plan));
        assert!(matches!(
            press(&mut app, KeyCode::Char('q')),
            Some(Effect::Quit)
        ));
    }

    /// Package managers and chsh need a password on Linux.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_real_run_asks_for_the_password_first() {
        let mut app = listed_app();
        let Some(Effect::ConfirmSudo(request)) = press(&mut app, KeyCode::Enter) else {
            panic!("expected the password prompt")
        };
        app.sudo_refused();
        assert!(matches!(app.screen(), Screen::Plan));
        assert!(app.message().is_some());
        run_args(Some(app.start_run(request)));
        assert!(matches!(app.screen(), Screen::Run { .. }));
    }

    #[cfg(windows)]
    #[test]
    fn the_restart_question_comes_before_the_other_keys() {
        let mut app = listed_app();
        run_args(press(&mut app, KeyCode::Enter));
        app.apply(AppEvent::Run(Event::Step {
            id: Step::Wsl,
            label: "WSL".into(),
            total: 1,
        }));
        let record = Record::new("WSL", Status::Installed, "", "reboot required");
        app.apply(AppEvent::Run(Event::Record(record)));
        app.apply(AppEvent::RunDone(Ok(Outcome::new(0, None))));

        assert!(press(&mut app, KeyCode::Char('q')).is_none());
        assert!(matches!(
            press(&mut app, KeyCode::Enter),
            Some(Effect::Restart)
        ));
        press(&mut app, KeyCode::Char('l'));
        assert!(matches!(
            press(&mut app, KeyCode::Char('q')),
            Some(Effect::Quit)
        ));
    }
}
