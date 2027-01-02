/// The `devsetup` command with these options, ready to be pasted into a terminal.
#[must_use]
pub fn command_text(args: &[String]) -> String {
    let quotes = Quotes::native();
    std::iter::once("devsetup".to_string())
        .chain(args.iter().map(|arg| quotes.around(arg)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// How the shells of a system keep a word with special characters together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quotes {
    /// zsh, bash and sh: nothing inside has a meaning.
    Single,
    /// PowerShell and cmd.
    Double,
}

impl Quotes {
    #[must_use]
    fn native() -> Self {
        if cfg!(windows) {
            Self::Double
        } else {
            Self::Single
        }
    }

    /// Words that no shell would change stay as they are.
    #[must_use]
    fn around(self, word: &str) -> String {
        if !word.is_empty() && word.chars().all(|character| self.leaves(character)) {
            return word.to_string();
        }
        match self {
            Self::Single => format!("'{}'", word.replace('\'', r"'\''")),
            // A backslash before the closing quote would escape it.
            Self::Double => {
                let trailing = word.len() - word.trim_end_matches('\\').len();
                format!("\"{word}{}\"", "\\".repeat(trailing))
            }
        }
    }

    fn leaves(self, character: char) -> bool {
        let is_plain = character.is_alphanumeric() || "_@%+=:,./-".contains(character);
        match self {
            Self::Single => is_plain,
            Self::Double => is_plain || "\\~".contains(character),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_options_stay_as_they_are() {
        let args = ["--log-dir", "logs/today", "--only", "git,uv"].map(String::from);
        assert_eq!(
            command_text(&args),
            "devsetup --log-dir logs/today --only git,uv"
        );
        assert_eq!(command_text(&[]), "devsetup");
    }

    #[test]
    fn a_value_with_a_space_stays_one_word() {
        let args = ["--log-dir", "my logs"].map(String::from);
        let wanted = if cfg!(windows) {
            "devsetup --log-dir \"my logs\""
        } else {
            "devsetup --log-dir 'my logs'"
        };
        assert_eq!(command_text(&args), wanted);
    }

    #[test]
    fn each_system_gets_its_own_quotes() {
        assert_eq!(Quotes::Single.around("it's $HOME"), r"'it'\''s $HOME'");
        assert_eq!(Quotes::Single.around(""), "''");
        assert_eq!(Quotes::Double.around(r"C:\logs"), r"C:\logs");
        assert_eq!(Quotes::Double.around(r"C:\my logs\"), r#""C:\my logs\\""#);
    }
}
