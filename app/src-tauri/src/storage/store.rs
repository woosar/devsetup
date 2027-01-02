use std::fs;
use std::path::PathBuf;

use anyhow::{Context as _, Result};
use devsetup::Environment;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::storage::known_tools_file::KnownToolsFile;
use crate::storage::settings_file::SettingsFile;
use crate::tracking::{CheckInterval, KnownTools};

const SETTINGS: &str = "app.json";
const KNOWN_TOOLS: &str = "last-check.json";

/// Reads and writes the app's files.
#[derive(Debug, Clone)]
pub struct Store {
    /// `None` without a home directory; then nothing is remembered.
    dir: Option<PathBuf>,
}

impl Store {
    #[must_use]
    pub fn new(env: &Environment) -> Self {
        Self {
            dir: env.state_dir(),
        }
    }

    #[must_use]
    pub fn check_interval(&self) -> CheckInterval {
        self.read::<SettingsFile>(SETTINGS)
            .map(CheckInterval::from)
            .unwrap_or_default()
    }

    pub fn save_check_interval(&self, interval: CheckInterval) -> Result<()> {
        self.write(SETTINGS, &SettingsFile::from(interval))
    }

    #[must_use]
    pub fn known_tools(&self) -> KnownTools {
        self.read::<KnownToolsFile>(KNOWN_TOOLS)
            .map(KnownTools::from)
            .unwrap_or_default()
    }

    pub fn save_known_tools(&self, known: &KnownTools) -> Result<()> {
        self.write(KNOWN_TOOLS, &KnownToolsFile::from(known))
    }

    /// A file that is missing or damaged counts as not there; the next write replaces it.
    fn read<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let text = fs::read_to_string(self.dir.as_ref()?.join(name)).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn write(&self, name: &str, content: &impl Serialize) -> Result<()> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        let path = dir.join(name);
        let text = serde_json::to_string_pretty(content)?;
        fs::create_dir_all(dir)
            .and_then(|()| fs::write(&path, text))
            .with_context(|| format!("cannot write {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use devsetup::{Record, Status, Step, StepReport};

    use super::*;

    fn store(dir: &tempfile::TempDir) -> Store {
        Store {
            dir: Some(dir.path().join("devsetup")),
        }
    }

    #[test]
    fn what_was_saved_is_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        assert_eq!(store.check_interval(), CheckInterval::Daily);
        store.save_check_interval(CheckInterval::Weekly).unwrap();
        assert_eq!(store.check_interval(), CheckInterval::Weekly);

        let mut report = StepReport::new(Step::Git, "Git".into());
        report.add_record(Record::new("Git", Status::WouldUpdate, "1.0", "-> 1.1"));
        let mut known = KnownTools::default();
        let at = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        assert_eq!(known.checked(at, [&report], &[Step::Git]).len(), 1);
        store.save_known_tools(&known).unwrap();
        assert_eq!(store.known_tools(), known);
    }

    #[test]
    fn a_damaged_file_and_an_unknown_step_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        fs::create_dir_all(dir.path().join("devsetup")).unwrap();
        let path = dir.path().join("devsetup").join(KNOWN_TOOLS);
        fs::write(&path, "{").unwrap();
        assert_eq!(store.known_tools(), KnownTools::default());
        fs::write(
            &path,
            r#"{"checkedAt":1,"announced":[],"tools":[{"step":"cobol","tool":"c","installed":"","latest":"","standing":"current"}]}"#,
        )
        .unwrap();
        assert!(store.known_tools().tools().is_empty());
    }
}
