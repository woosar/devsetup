use crate::tracking::tool_status::{Standing, ToolStatus};

/// The updates that the user was told about, so that nobody hears of one twice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Announced(Vec<AnnouncedUpdate>);

/// An update of a tool to a version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnouncedUpdate {
    tool: String,
    version: String,
}

impl AnnouncedUpdate {
    #[must_use]
    pub fn new(tool: String, version: String) -> Self {
        Self { tool, version }
    }

    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }

    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }
}

impl From<&ToolStatus> for AnnouncedUpdate {
    fn from(status: &ToolStatus) -> Self {
        Self::new(status.tool().into(), status.latest().into())
    }
}

impl FromIterator<AnnouncedUpdate> for Announced {
    fn from_iter<I: IntoIterator<Item = AnnouncedUpdate>>(updates: I) -> Self {
        Self(updates.into_iter().collect())
    }
}

impl Announced {
    pub fn iter(&self) -> impl Iterator<Item = &AnnouncedUpdate> {
        self.0.iter()
    }

    /// Forgets the tools that are current again, so that their next update is news. A tool that
    /// a check could not look at stays, or it would be announced again once the network is back.
    pub fn forget_current(&mut self, tools: &[ToolStatus]) {
        self.0.retain(|update| {
            !tools.iter().any(|status| {
                status.standing() == Standing::Current && status.tool() == update.tool
            })
        });
    }

    /// Returns those of `updates` that are new and remembers them.
    #[must_use]
    pub fn announce(&mut self, updates: &[ToolStatus]) -> Vec<ToolStatus> {
        let news: Vec<ToolStatus> = updates
            .iter()
            .filter(|status| !self.0.contains(&AnnouncedUpdate::from(*status)))
            .cloned()
            .collect();
        self.0
            .retain(|update| !news.iter().any(|status| status.tool() == update.tool));
        self.0.extend(news.iter().map(AnnouncedUpdate::from));
        news
    }
}

#[cfg(test)]
mod tests {
    use devsetup::Step;

    use super::*;

    fn git(latest: &str, standing: Standing) -> ToolStatus {
        ToolStatus::new(
            Step::Git,
            "Git".into(),
            "2.51.0".into(),
            latest.into(),
            standing,
        )
    }

    #[test]
    fn an_update_is_news_once_per_version() {
        let mut announced = Announced::default();
        let update = [git("2.52.0", Standing::Outdated)];
        assert_eq!(announced.announce(&update), update);
        assert!(announced.announce(&update).is_empty());
        assert_eq!(
            announced
                .announce(&[git("2.53.0", Standing::Outdated)])
                .len(),
            1
        );
        assert_eq!(announced.iter().count(), 1);
    }

    #[test]
    fn only_a_current_tool_is_forgotten() {
        let mut announced = Announced::default();
        let update = [git("2.52.0", Standing::Outdated)];
        assert_eq!(announced.announce(&update).len(), 1);
        announced.forget_current(&[git("", Standing::Unclear)]);
        assert!(announced.announce(&update).is_empty());
        announced.forget_current(&[git("2.52.0", Standing::Current)]);
        assert_eq!(announced.announce(&update).len(), 1);
    }
}
