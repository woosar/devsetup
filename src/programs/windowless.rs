use std::process::Command;

/// Keeps `command` from opening a console window. Windows gives a console program a new one
/// when the program that starts it has none to share, as in the desktop app. In a terminal
/// this changes nothing.
#[cfg(windows)]
pub fn keep_windowless(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if !has_console() {
        command.creation_flags(CREATE_NO_WINDOW);
    }
}

#[cfg(not(windows))]
pub fn keep_windowless(_: &mut Command) {}

#[cfg(windows)]
fn has_console() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleCP() -> u32;
    }
    // SAFETY: it takes no arguments and only reads the state of this process. Without a console
    // it fails and returns 0, which is no code page.
    unsafe { GetConsoleCP() != 0 }
}
