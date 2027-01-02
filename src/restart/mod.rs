//! Restarting Windows in the middle of the setup, and coming back after the sign-in. Shared by
//! the interfaces, which start again in different ways.

mod resume;
mod session;

pub use resume::{RESTART_DELAY_SECONDS, ResumeIn, restart};
pub use session::Session;
