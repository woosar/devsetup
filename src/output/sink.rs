use std::sync::Mutex;

use crate::output::Event;

type Sink = Box<dyn Fn(Event) + Send>;

/// Where a screen receives the run's output instead of the console; `None` prints again.
static SINK: Mutex<Option<Sink>> = Mutex::new(None);

pub fn set_sink(sink: Option<Sink>) {
    *SINK.lock().unwrap_or_else(|poison| poison.into_inner()) = sink;
}

pub fn publishing() -> bool {
    SINK.lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .is_some()
}

pub fn publish(event: Event) {
    if let Some(sink) = SINK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .as_ref()
    {
        sink(event);
    }
}
