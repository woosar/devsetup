use anyhow::Result;
use serde_json::{Value, json};

/// Windows Terminal accepts comments and trailing commas; serde_json does not.
pub fn parse_jsonc(text: &str) -> Result<Value> {
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    Ok(serde_json::from_str(&strip_trailing_commas(
        &strip_comments(text),
    ))?)
}

#[must_use]
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        match (in_string, c, chars.peek()) {
            (true, '\\', _) => {
                out.push(c);
                out.extend(chars.next());
            }
            (_, '"', _) => {
                in_string = !in_string;
                out.push(c);
            }
            (false, '/', Some('/')) => skip_line(&mut chars),
            (false, '/', Some('*')) => skip_block(&mut chars),
            _ => out.push(c),
        }
    }
    out
}

fn skip_line(chars: &mut std::iter::Peekable<std::str::Chars>) {
    for c in chars.by_ref() {
        if c == '\n' {
            return;
        }
    }
}

fn skip_block(chars: &mut std::iter::Peekable<std::str::Chars>) {
    chars.next();
    let mut previous = ' ';
    for c in chars.by_ref() {
        if previous == '*' && c == '/' {
            return;
        }
        previous = c;
    }
}

#[must_use]
fn strip_trailing_commas(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let closes_next = |index: usize| {
        chars[index + 1..]
            .iter()
            .find(|c| !c.is_whitespace())
            .is_some_and(|c| *c == '}' || *c == ']')
    };
    let mut in_string = false;
    let mut escaped = false;
    let mut out = String::with_capacity(text.len());
    for (index, c) in chars.iter().enumerate() {
        let trailing = !in_string && *c == ',' && closes_next(index);
        in_string ^= *c == '"' && !escaped;
        escaped = *c == '\\' && !escaped;
        if !trailing {
            out.push(*c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_settings_with_comments_and_trailing_commas() {
        let text = "{\n  // comment\n  \"a\": \"http://x\", /* block */\n  \"b\": [1, 2,],\n}\n";
        assert_eq!(
            parse_jsonc(text).unwrap(),
            json!({"a": "http://x", "b": [1, 2]})
        );
    }
}
