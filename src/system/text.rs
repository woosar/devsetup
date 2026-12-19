/// Strips ANSI escapes, carriage returns, spinner frames and progress bars from tool output.
#[must_use]
pub fn clean_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| {
            let mut clean = String::new();
            let mut chars = line.chars().peekable();
            while let Some(character) = chars.next() {
                if character == '\x1b' {
                    if chars.peek() == Some(&'[') {
                        chars.next();
                        for next in chars.by_ref() {
                            if next.is_ascii_alphabetic() {
                                break;
                            }
                        }
                    }
                    continue;
                }
                if character != '\r' && character != '\x08' {
                    clean.push(character);
                }
            }
            clean.trim_end().to_string()
        })
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty()
                && !matches!(trimmed, "-" | "\\" | "|" | "/")
                && !trimmed.contains(['█', '▒'])
        })
        .collect()
}

/// Compares file contents ignoring CR, so a CRLF checkout still counts as identical.
#[must_use]
pub fn same_text(left: &str, right: &str) -> bool {
    left.replace('\r', "") == right.replace('\r', "")
}
