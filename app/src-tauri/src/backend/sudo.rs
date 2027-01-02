//! Asking sudo for its confirmation before a run on Linux, whose steps call it for system
//! packages. sudo remembers the confirmation for a while, so the password is needed only once.

use std::fmt;
use std::io::{ErrorKind, Write};
use std::process::{Command, Stdio};

use serde::Deserialize;

/// What the user typed. It goes to sudo and nowhere else, not even into debug output.
#[derive(Clone, Deserialize)]
#[serde(transparent)]
pub struct Password(String);

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password(…)")
    }
}

/// Whether sudo would ask for a password now. Without sudo there is none to give; if a step
/// needs it, the step says so.
#[must_use]
pub fn needs_password() -> bool {
    let answer = Command::new("sudo")
        .args(["-n", "-v"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match answer {
        Ok(status) => !status.success(),
        Err(err) => err.kind() != ErrorKind::NotFound,
    }
}

/// Gives sudo the password through its input, since arguments are visible to other users.
pub fn confirm(password: &Password) -> Result<(), String> {
    let cannot_start = |err| format!("cannot ask sudo: {err}");
    let mut sudo = Command::new("sudo")
        .args(["-S", "-v", "-p", ""])
        // For the messages that `reason` looks for.
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(cannot_start)?;
    if let Some(mut input) = sudo.stdin.take() {
        // sudo may have refused before it read the password; its answer below says so.
        let _ = writeln!(input, "{}", password.0);
    }
    let answer = sudo.wait_with_output().map_err(cannot_start)?;
    if answer.status.success() {
        return Ok(());
    }
    Err(reason(&String::from_utf8_lossy(&answer.stderr)))
}

/// sudo's refusal in one sentence.
#[must_use]
fn reason(message: &str) -> String {
    let is_wrong = ["incorrect password", "Authentication failure", "try again"]
        .iter()
        .any(|hint| message.to_lowercase().contains(&hint.to_lowercase()));
    if is_wrong {
        return "That password is wrong.".into();
    }
    message
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .map_or("sudo did not accept the password.".into(), |line| {
            line.trim().to_string()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_hides_the_password() {
        let password: Password = serde_json::from_str("\"hunter2\"").unwrap();
        assert_eq!(password.0, "hunter2");
        assert!(!format!("{password:?}").contains("hunter2"));
    }

    #[test]
    fn a_refusal_becomes_one_sentence() {
        let wrong = "Sorry, try again.\nsudo: no password was provided\nsudo: 1 incorrect password attempt\n";
        assert_eq!(reason(wrong), "That password is wrong.");
        assert_eq!(
            reason("\nmia is not in the sudoers file.\n"),
            "mia is not in the sudoers file."
        );
        assert_eq!(reason(""), "sudo did not accept the password.");
    }
}
