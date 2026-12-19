use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

/// A dotted version such as `2.51.0`, `v0.40.3` or `11.0.100-rc.1.25451.107`.
///
/// Versions compare by release order: `11.0.100-preview.7` < `11.0.100-rc.1` <
/// `11.0.100-rc.2` < `11.0.100`. Spellings of the same release are equal: trailing zero parts
/// don't count (`2.6.1.0` == `2.6.1`), and neither do a leading `v`, build metadata after a
/// `+` and the separators in the suffix (`rc1`, `rc-1` and `rc.1`). `Display` keeps the text
/// as it was written.
#[derive(Debug, Clone)]
pub struct Version {
    text: String,
    /// Without trailing zeros, so that comparing the lists is enough.
    numbers: Vec<u64>,
    stage: Stage,
}

/// Declared in release order, which the derived `Ord` relies on.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Stage {
    Prerelease(Vec<Label>),
    Release,
}

/// One run of digits or letters in a prerelease suffix: `rc1` is a word and a number.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Label {
    Number(u64),
    Word(String),
}

impl Version {
    /// The first version with at least two parts in `text`, such as a program's output:
    /// `2.51.0` from `git version 2.51.0.windows.1`.
    #[must_use]
    pub fn find_in(text: &str) -> Option<Self> {
        text.char_indices()
            .filter(|(index, character)| {
                character.is_ascii_digit() && can_precede_version(&text[..*index])
            })
            .find_map(|(index, _)| Self::at_start_of(&text[index..]))
    }

    fn at_start_of(text: &str) -> Option<Self> {
        let numbers = leading(text, |c| c.is_ascii_digit() || c == '.').trim_end_matches('.');
        if !numbers.contains('.') {
            return None;
        }
        let suffix = text[numbers.len()..]
            .strip_prefix('-')
            .map(|rest| leading(rest, is_suffix_character))
            .map(|suffix| suffix.trim_end_matches(['.', '-']))
            .filter(|suffix| !suffix.is_empty());
        match suffix {
            Some(suffix) => format!("{numbers}-{suffix}").parse().ok(),
            None => numbers.parse().ok(),
        }
    }

    /// `text` as a version if it is `x.y.z` with numeric parts only, no prerelease suffix.
    #[must_use]
    pub fn full(text: &str) -> Option<Self> {
        let version: Self = text.parse().ok()?;
        let is_full = text.split('.').count() == 3 && !version.is_prerelease();
        is_full.then_some(version)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn is_prerelease(&self) -> bool {
        match self.stage {
            Stage::Prerelease(_) => true,
            Stage::Release => false,
        }
    }

    /// Whether this is at least `minimum` when prerelease suffixes don't count: `33.0-rc1`
    /// meets `33.0`, although it sorts before it. A release candidate already has what the
    /// minimum asks for.
    #[must_use]
    pub fn meets_minimum(&self, minimum: &Self) -> bool {
        self.numbers >= minimum.numbers
    }

    /// Whether `tag` names this version, such as the tag of the newest release.
    #[must_use]
    pub fn is_tagged(&self, tag: &str) -> bool {
        tag.parse().is_ok_and(|tagged: Self| tagged == *self)
    }

    /// What versions are compared by: everything except the spelling.
    fn release_order(&self) -> (&[u64], &Stage) {
        (&self.numbers, &self.stage)
    }
}

impl FromStr for Version {
    type Err = InvalidVersion;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        let invalid = || InvalidVersion(text.to_string());
        let release = text.strip_prefix('v').unwrap_or(text);
        let release = release
            .split_once('+')
            .map_or(release, |(version, _)| version);
        let (numbers, stage) = match release.split_once('-') {
            Some((numbers, suffix)) => (numbers, Stage::prerelease(suffix).ok_or_else(invalid)?),
            None => (release, Stage::Release),
        };
        let mut numbers = numbers
            .split('.')
            .map(|part| part.parse().map_err(|_| invalid()))
            .collect::<Result<Vec<u64>, _>>()?;
        let significant = numbers
            .iter()
            .rposition(|part| *part != 0)
            .map_or(0, |last| last + 1);
        numbers.truncate(significant);
        Ok(Self {
            text: text.to_string(),
            numbers,
            stage,
        })
    }
}

impl Stage {
    /// The stage that a suffix such as `rc.1.25451.107` stands for; `None` if it isn't one.
    fn prerelease(suffix: &str) -> Option<Self> {
        let labels: Vec<Label> = suffix.split(['.', '-']).flat_map(Label::all_in).collect();
        (suffix.chars().all(is_suffix_character) && !labels.is_empty())
            .then_some(Self::Prerelease(labels))
    }
}

impl Label {
    /// Splits where digits and letters meet: `rc1` becomes `rc` and `1`.
    fn all_in(chunk: &str) -> Vec<Self> {
        chunk
            .as_bytes()
            .chunk_by(|left, right| left.is_ascii_digit() == right.is_ascii_digit())
            .map(|run| Self::new(&String::from_utf8_lossy(run)))
            .collect()
    }

    fn new(run: &str) -> Self {
        if run.starts_with(|c: char| c.is_ascii_digit()) {
            Self::Number(run.parse().unwrap_or(u64::MAX))
        } else {
            Self::Word(run.to_lowercase())
        }
    }
}

/// A version starts a word, or follows a `v`.
fn can_precede_version(before: &str) -> bool {
    before
        .chars()
        .next_back()
        .is_none_or(|c| c == 'v' || !c.is_ascii_alphanumeric())
}

fn is_suffix_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '.' | '-')
}

/// The longest start of `text` in which every character is `wanted`.
fn leading(text: &str, wanted: impl Fn(char) -> bool) -> &str {
    let end = text.find(|c| !wanted(c)).unwrap_or(text.len());
    &text[..end]
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.text)
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.release_order() == other.release_order()
    }
}

impl Eq for Version {}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.release_order().cmp(&other.release_order())
    }
}

impl Hash for Version {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.release_order().hash(state);
    }
}

/// The text is not a version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidVersion(String);

impl fmt::Display for InvalidVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "'{}' is not a version", self.0)
    }
}

impl std::error::Error for InvalidVersion {}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        text.parse().unwrap()
    }

    fn found(text: &str) -> Option<String> {
        Version::find_in(text).map(|version| version.to_string())
    }

    #[test]
    fn prereleases_sort_before_their_release() {
        let order = [
            "11.0.100-preview.7.25380.108",
            "11.0.100-rc.1.25451.107",
            "11.0.100-rc.2.25502.107",
            "11.0.100",
            "11.0.101",
        ];
        assert!(order.map(version).is_sorted_by(|left, right| left < right));
        assert!(version("1.92.0-beta.9") < version("1.92.0-beta.10"));
    }

    #[test]
    fn release_spellings_compare_equal() {
        assert_eq!(version("2.6.1.0"), version("v2.6.1"));
        assert_eq!(version("34.0-rc1"), version("34.0-rc-1"));
        assert_eq!(version("34.0-RC.1"), version("34.0-rc1"));
        assert_eq!(version("13.4.6+87fe259e"), version("13.4.6"));
        assert!(version("0.40.3").is_tagged("v0.40.3"));
        assert!(!version("0.40.3").is_tagged("nightly"));
    }

    #[test]
    fn a_prerelease_meets_the_minimum_of_its_release() {
        let minimum = version("33.0");
        for enough in ["33.0-rc1", "33", "33.0.0", "33.1", "34.0"] {
            assert!(version(enough).meets_minimum(&minimum), "{enough}");
        }
        for too_old in ["32.9", "3.33.0", "32.9-rc1"] {
            assert!(!version(too_old).meets_minimum(&minimum), "{too_old}");
        }
    }

    #[test]
    fn finds_versions_in_tool_output() {
        for (output, expected) in [
            ("git version 2.51.0.windows.1", "2.51.0"),
            (
                "rustc 1.99.0-beta.3 (5f94df478 2026-08-27)",
                "1.99.0-beta.3",
            ),
            (
                "Client Version: v1.34.1\nKustomize Version: v5.7.1",
                "1.34.1",
            ),
            ("libprotoc 34.0-rc1.", "34.0-rc1"),
            ("13.4.6+87fe259e", "13.4.6"),
            ("x86_64 build 7, release 1.2-", "1.2"),
        ] {
            assert_eq!(found(output).as_deref(), Some(expected), "{output}");
        }
        assert_eq!(found("build 2025, commit a1.b2"), None);
    }

    #[test]
    fn only_complete_releases_are_full_versions() {
        assert!(Version::full("22.14.0").is_some());
        for text in [
            "22",
            "22.14",
            "27.0.0-alpha",
            "27.0.0-alpha.0.1.0",
            "latest",
        ] {
            assert!(Version::full(text).is_none(), "{text}");
        }
    }

    #[test]
    fn text_is_kept_as_written() {
        assert_eq!(version(" v2.6.1.0\n").to_string(), "v2.6.1.0");
    }

    #[test]
    fn other_text_is_rejected() {
        for text in [
            "",
            "latest",
            "1.x",
            "1..2",
            "1.2-",
            "1.2-rc 1",
            "1:2.34-1ubuntu1",
        ] {
            assert!(text.parse::<Version>().is_err(), "{text}");
        }
    }
}
