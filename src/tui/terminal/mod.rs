//! The top layer of the screen: it draws the state, reads the keys, and carries out what the
//! state asks for.

mod event_loop;
mod handover;
mod resume;
mod worker;

pub use event_loop::run;
