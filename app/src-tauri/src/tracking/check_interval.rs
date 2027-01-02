use std::fmt;
use std::str::FromStr;
use std::time::Duration;

/// How often the app checks for updates on its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CheckInterval {
    SixHours,
    TwelveHours,
    #[default]
    Daily,
    Weekly,
    Off,
}

const HOUR: u64 = 60 * 60;

impl CheckInterval {
    const ALL: [Self; 5] = [
        Self::SixHours,
        Self::TwelveHours,
        Self::Daily,
        Self::Weekly,
        Self::Off,
    ];

    /// `None` if it never checks.
    #[must_use]
    pub fn duration(self) -> Option<Duration> {
        let hours = match self {
            Self::SixHours => 6,
            Self::TwelveHours => 12,
            Self::Daily => 24,
            Self::Weekly => 7 * 24,
            Self::Off => return None,
        };
        Some(Duration::from_secs(hours * HOUR))
    }

    /// How the settings file and the window spell it.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::SixHours => "6h",
            Self::TwelveHours => "12h",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Off => "off",
        }
    }
}

impl FromStr for CheckInterval {
    type Err = UnknownInterval;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|interval| interval.id() == id)
            .ok_or_else(|| UnknownInterval(id.into()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownInterval(String);

impl fmt::Display for UnknownInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown check interval '{}'", self.0)
    }
}

impl std::error::Error for UnknownInterval {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_parses_back() {
        for interval in CheckInterval::ALL {
            assert_eq!(interval.id().parse(), Ok(interval));
        }
        assert!("hourly".parse::<CheckInterval>().is_err());
    }
}
