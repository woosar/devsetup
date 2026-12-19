/// The only option the interactive screen takes; any other argument means the command line.
const RESUME_FLAG: &str = "--resume";

/// How this start of the interactive screen came about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    New,
    /// Started by the restart that the screen scheduled: continue where the setup stopped.
    Resumed,
}

impl Session {
    /// `None` if the arguments are for the command line.
    #[must_use]
    pub fn from_args(args: &[String]) -> Option<Self> {
        if args.is_empty() {
            Some(Self::New)
        } else if args.iter().all(|arg| arg == RESUME_FLAG) {
            Some(Self::Resumed)
        } else {
            None
        }
    }

    #[must_use]
    pub fn resume_flag() -> &'static str {
        RESUME_FLAG
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_no_options_or_resume_only() {
        assert_eq!(Session::from_args(&[]), Some(Session::New));
        assert_eq!(
            Session::from_args(&["--resume".into()]),
            Some(Session::Resumed)
        );
        for other in [vec!["--dry-run"], vec!["--resume", "--dry-run"]] {
            let args: Vec<String> = other.into_iter().map(str::to_string).collect();
            assert_eq!(Session::from_args(&args), None);
        }
    }
}
