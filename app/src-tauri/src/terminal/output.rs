use std::collections::VecDeque;
use std::fmt;
use std::sync::{Condvar, Mutex, MutexGuard};

use tauri::ipc::{Channel, InvokeResponseBody};

/// What a window that connects later still gets to see.
const KEPT_BYTES: usize = 256 * 1024;
/// How far the program may be ahead of the window before it has to wait. Without a limit, a
/// program that prints without end would fill the memory of the window.
const AHEAD_BYTES: usize = 512 * 1024;

/// What the program in the terminal prints, on its way to the window.
#[derive(Debug, Default)]
pub struct Output {
    state: Mutex<OutputState>,
    changed: Condvar,
}

#[derive(Default)]
struct OutputState {
    window: Option<Channel<InvokeResponseBody>>,
    /// The latest bytes.
    kept: VecDeque<u8>,
    /// How many bytes the window got but hasn't drawn yet.
    ahead: usize,
    ending: Ending,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Ending {
    #[default]
    Open,
    /// The terminal is gone, so nobody waits for the window any more.
    Closed,
}

/// By hand, because a channel has none.
impl fmt::Debug for OutputState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OutputState")
            .field("is_connected", &self.window.is_some())
            .field("kept", &self.kept.len())
            .field("ahead", &self.ahead)
            .field("ending", &self.ending)
            .finish()
    }
}

impl OutputState {
    fn keep(&mut self, bytes: &[u8]) {
        self.kept.extend(bytes);
        let excess = self.kept.len().saturating_sub(KEPT_BYTES);
        self.kept.drain(..excess);
    }

    /// The window may be gone already; then the program goes on without it.
    fn send(&mut self, bytes: Vec<u8>) {
        let Some(window) = &self.window else { return };
        let length = bytes.len();
        match window.send(InvokeResponseBody::Raw(bytes)) {
            Ok(()) => self.ahead += length,
            Err(_) => {
                self.window = None;
                self.ahead = 0;
            }
        }
    }

    fn must_wait(&self) -> bool {
        self.ending == Ending::Open && self.ahead > AHEAD_BYTES
    }
}

impl Output {
    /// Shows `bytes` in the window, and waits while it can't keep up.
    pub fn print(&self, bytes: &[u8]) {
        let mut state = self.lock();
        state.keep(bytes);
        state.send(bytes.to_vec());
        drop(
            self.changed
                .wait_while(state, |state| state.must_wait())
                .unwrap_or_else(|poison| poison.into_inner()),
        );
    }

    /// Sends `window` what was printed so far, and everything from now on.
    pub fn connect(&self, window: Channel<InvokeResponseBody>) {
        let mut state = self.lock();
        state.window = Some(window);
        state.ahead = 0;
        let kept: Vec<u8> = state.kept.iter().copied().collect();
        if !kept.is_empty() {
            state.send(kept);
        }
        self.changed.notify_all();
    }

    /// The window drew `bytes` more.
    pub fn drawn(&self, bytes: usize) {
        let mut state = self.lock();
        state.ahead = state.ahead.saturating_sub(bytes);
        self.changed.notify_all();
    }

    pub fn close(&self) {
        let mut state = self.lock();
        state.ending = Ending::Closed;
        state.window = None;
        self.changed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, OutputState> {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};
    use std::thread;
    use std::time::Duration;

    use super::*;

    fn window() -> (Channel<InvokeResponseBody>, mpsc::Receiver<Vec<u8>>) {
        let (sender, received) = mpsc::channel();
        let channel = Channel::new(move |body| {
            match body {
                InvokeResponseBody::Raw(bytes) => sender.send(bytes).unwrap(),
                InvokeResponseBody::Json(_) => panic!("the output is raw"),
            }
            Ok(())
        });
        (channel, received)
    }

    #[test]
    fn a_window_that_connects_late_gets_what_was_printed() {
        let output = Output::default();
        output.print(b"early ");
        let (channel, received) = window();
        output.connect(channel);
        output.print(b"late");
        assert_eq!(
            received.try_iter().collect::<Vec<_>>().concat(),
            b"early late"
        );
    }

    #[test]
    fn only_the_latest_output_is_kept() {
        let output = Output::default();
        output.print(&vec![b'a'; KEPT_BYTES]);
        output.print(b"end");
        let (channel, received) = window();
        output.connect(channel);
        let kept = received.recv().unwrap();
        assert_eq!(kept.len(), KEPT_BYTES);
        assert!(kept.ends_with(b"aend"));
    }

    #[test]
    fn a_program_waits_until_the_window_catches_up_or_the_terminal_closes() {
        for release in [|output: &Output| output.drawn(AHEAD_BYTES), Output::close] {
            let output = Arc::new(Output::default());
            let (channel, _received) = window();
            output.connect(channel);
            let (done, is_done) = mpsc::channel();
            let printing = Arc::clone(&output);
            thread::spawn(move || {
                printing.print(&vec![b'a'; AHEAD_BYTES + 1]);
                done.send(()).unwrap();
            });
            assert!(is_done.recv_timeout(Duration::from_millis(100)).is_err());
            release(&output);
            is_done.recv_timeout(Duration::from_secs(5)).unwrap();
        }
    }
}
