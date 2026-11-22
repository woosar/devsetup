use anyhow::{Result, bail};

/// The only option the interactive screen takes; any other argument means the command line.
const RESUME_FLAG: &str = "--resume";

#[derive(Debug, Default)]
pub struct TuiArgs {
    /// Started by the restart the screen scheduled: continue where the setup stopped.
    pub resume: bool,
}

impl TuiArgs {
    pub fn parse(args: &[String]) -> Result<Self> {
        let mut parsed = Self::default();
        for arg in args {
            match arg.as_str() {
                RESUME_FLAG => parsed.resume = true,
                other => bail!("'{other}' is a command-line option"),
            }
        }
        Ok(parsed)
    }

    pub fn resume_flag() -> &'static str {
        RESUME_FLAG
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_no_options_or_resume_only() {
        assert!(!TuiArgs::parse(&[]).unwrap().resume);
        assert!(TuiArgs::parse(&["--resume".into()]).unwrap().resume);
        assert!(TuiArgs::parse(&["--dry-run".into()]).is_err());
    }
}
