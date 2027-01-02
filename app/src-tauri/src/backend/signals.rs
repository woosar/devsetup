use std::sync::mpsc::Sender;

use crate::tracking::{Overview, ToolStatus};

/// What happens outside the window: in the tray and as notifications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// The tray has something else to show.
    Overview(Overview),
    /// A check found updates that the user doesn't know of.
    News(Vec<ToolStatus>),
}

/// The way to the tray, as soon as something listens.
#[derive(Debug, Default)]
pub struct Signals {
    listener: Option<Sender<Signal>>,
    /// The latest one, because most changes of the state don't show in the tray.
    shown: Option<Overview>,
}

impl Signals {
    #[must_use]
    pub fn to(listener: Sender<Signal>) -> Self {
        Self {
            listener: Some(listener),
            shown: None,
        }
    }

    pub fn show(&mut self, overview: Overview) {
        if self.shown.as_ref() != Some(&overview) {
            self.shown = Some(overview.clone());
            self.send(Signal::Overview(overview));
        }
    }

    pub fn send(&self, signal: Signal) {
        if let Some(listener) = &self.listener {
            // Nobody listens any more when the app ends.
            let _ = listener.send(signal);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn the_same_overview_is_sent_once() {
        let (sender, receiver) = mpsc::channel();
        let mut signals = Signals::to(sender);
        signals.show(Overview::default());
        signals.show(Overview::default());
        assert_eq!(receiver.try_iter().count(), 1);
    }
}
