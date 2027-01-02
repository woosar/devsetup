/// Which part of a running log the screen shows.
#[derive(Debug, Clone, Default)]
pub struct LogView {
    range: LogRange,
    position: LogPosition,
    /// The first line shown while scrolled. Kept while following, so `f` goes back to it.
    scroll: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LogRange {
    #[default]
    CurrentStep,
    AllSteps,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum LogPosition {
    /// The newest lines.
    #[default]
    Following,
    Scrolled,
}

impl LogView {
    #[must_use]
    pub fn range(&self) -> LogRange {
        self.range
    }

    /// The first line to show; `None` while it follows the newest ones.
    #[must_use]
    pub fn first_line(&self) -> Option<usize> {
        match self.position {
            LogPosition::Following => None,
            LogPosition::Scrolled => Some(self.scroll),
        }
    }

    /// Scrolls from what is on the screen. `end` is the position of the newest lines, which is
    /// as far as it goes.
    pub fn scroll_by(&mut self, delta: isize, end: usize) {
        let shown = self.first_line().unwrap_or(end).min(end);
        self.position = LogPosition::Scrolled;
        self.scroll = shown.saturating_add_signed(delta).min(end);
    }

    pub fn toggle_following(&mut self) {
        self.position = match self.position {
            LogPosition::Following => LogPosition::Scrolled,
            LogPosition::Scrolled => LogPosition::Following,
        };
    }

    pub fn toggle_range(&mut self) {
        self.range = match self.range {
            LogRange::CurrentStep => LogRange::AllSteps,
            LogRange::AllSteps => LogRange::CurrentStep,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_stops_following() {
        let mut view = LogView::default();
        assert_eq!(view.first_line(), None);
        view.scroll_by(-2, 4);
        assert_eq!(view.first_line(), Some(2));
        view.toggle_following();
        assert_eq!(view.first_line(), None);
        view.toggle_following();
        assert_eq!(view.first_line(), Some(2));
    }

    #[test]
    fn scrolling_ends_at_the_newest_lines() {
        let mut view = LogView::default();
        (0..3).for_each(|_| view.scroll_by(10, 4));
        assert_eq!(view.first_line(), Some(4));
        view.scroll_by(-1, 4);
        assert_eq!(view.first_line(), Some(3));
        view.scroll_by(-10, 4);
        assert_eq!(view.first_line(), Some(0));
    }
}
