use std::fmt;
use std::str::FromStr;

/// The .NET major version that `--dotnet-channel` asks for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DotNetChannel {
    /// The newest one.
    #[default]
    Latest,
    Major(u32),
}

impl FromStr for DotNetChannel {
    type Err = InvalidDotNetChannel;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim().to_lowercase();
        if text == "latest" {
            return Ok(Self::Latest);
        }
        text.strip_suffix(".0")
            .unwrap_or(&text)
            .parse()
            .map(Self::Major)
            .map_err(|_| InvalidDotNetChannel)
    }
}

impl fmt::Display for DotNetChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Latest => f.pad("latest"),
            Self::Major(major) => major.fmt(f),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidDotNetChannel;

impl fmt::Display for InvalidDotNetChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("use 'latest' or a major version like 10")
    }
}

impl std::error::Error for InvalidDotNetChannel {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_latest_or_a_major_version() {
        assert_eq!("latest".parse(), Ok(DotNetChannel::Latest));
        assert_eq!("10".parse(), Ok(DotNetChannel::Major(10)));
        assert_eq!("10.0".parse(), Ok(DotNetChannel::Major(10)));
        for text in ["", "lts", "10.0.1xx", "10.1", "-1"] {
            assert!(text.parse::<DotNetChannel>().is_err(), "{text}");
        }
    }
}
