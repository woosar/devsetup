use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;

/// Collects what arrives in quick succession, so that a program that prints thousands of lines
/// doesn't update the window thousands of times. Ends when the sender is gone.
#[derive(Debug)]
pub struct Batches<T> {
    received: Receiver<T>,
}

/// Short enough to look immediate, and long enough for a burst of output.
const PAUSE: Duration = Duration::from_millis(40);

impl<T> Batches<T> {
    #[must_use]
    pub fn new(received: Receiver<T>) -> Self {
        Self { received }
    }
}

impl<T> Iterator for Batches<T> {
    type Item = Vec<T>;

    fn next(&mut self) -> Option<Self::Item> {
        let first = self.received.recv().ok()?;
        thread::sleep(PAUSE);
        Some(
            std::iter::once(first)
                .chain(self.received.try_iter())
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn a_burst_becomes_one_batch_in_order() {
        let (sender, received) = mpsc::channel();
        (0..1000).for_each(|number| sender.send(number).unwrap());
        drop(sender);
        let batches: Vec<Vec<i32>> = Batches::new(received).collect();
        assert_eq!(batches, [(0..1000).collect::<Vec<_>>()]);
    }
}
