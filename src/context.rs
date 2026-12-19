use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use serde_json::Value;

use crate::options::{CliArgs, Track};
use crate::output::Reporter;
use crate::packages::{PackageManager, Packages};
use crate::programs::Programs;
use crate::system::{Environment, Platform, Version};

/// Everything a step needs: the options, the platform, output, programs, and network access.
#[derive(Debug)]
pub struct Context {
    pub args: CliArgs,
    pub env: Environment,
    pub platform: Platform,
    pub out: Reporter,
    pub programs: Programs,
    pub packages: Packages,
    http: ureq::Agent,
    /// Set once `apt-get update` ran, so it happens at most once per run.
    pub apt_refreshed: bool,
}

impl Context {
    pub fn new(
        args: CliArgs,
        env: Environment,
        platform: Platform,
        out: Reporter,
        programs: Programs,
    ) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(600)))
            .user_agent(concat!("devsetup/", env!("CARGO_PKG_VERSION")))
            .build();
        let packages = Packages::new(PackageManager::for_platform(&platform));
        Self {
            args,
            env,
            platform,
            out,
            programs,
            packages,
            http: config.into(),
            apt_refreshed: false,
        }
    }

    pub fn dry_run(&self) -> bool {
        self.args.is_dry_run()
    }

    pub fn http_text(&self, url: &str) -> Result<String> {
        self.with_retries(url, || self.http_text_once(url))
    }

    fn http_text_once(&self, url: &str) -> Result<String> {
        let mut request = self.http.get(url);
        // Unauthenticated GitHub API calls are limited to 60 per hour.
        if url.starts_with("https://api.github.com/")
            && let Some(token) = self.env.github_token()
        {
            request = request.header("Authorization", &format!("Bearer {token}"));
        }
        let text = request
            .call()
            .with_context(|| format!("GET {url} failed"))?
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_string()
            .with_context(|| format!("reading {url} failed"))?;
        Ok(text)
    }

    pub fn http_json(&self, url: &str) -> Result<Value> {
        let text = self.http_text(url)?;
        serde_json::from_str(&text).with_context(|| format!("{url} did not return valid JSON"))
    }

    /// Streams `url` into `destination`, creating parent directories as needed.
    pub fn download(&self, url: &str, destination: &Path) -> Result<()> {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("cannot create {}", parent.display()))?;
        }
        self.with_retries(url, || self.download_once(url, destination))
    }

    fn download_once(&self, url: &str, destination: &Path) -> Result<()> {
        let response = self
            .http
            .get(url)
            .call()
            .with_context(|| format!("download of {url} failed"))?;
        let mut reader = response.into_body().into_reader();
        let mut file = File::create(destination)
            .with_context(|| format!("cannot create {}", destination.display()))?;
        io::copy(&mut reader, &mut file)
            .with_context(|| format!("download of {url} was interrupted"))?;
        Ok(())
    }

    /// Retries transient network failures (dropped connections, timeouts, 5xx) up to three
    /// times with a growing pause. A 4xx answer is final and returned at once.
    fn with_retries<T>(&self, url: &str, operation: impl Fn() -> Result<T>) -> Result<T> {
        const ATTEMPTS: u32 = 3;
        let mut attempt = 1;
        loop {
            match operation() {
                Ok(value) => return Ok(value),
                Err(err) => {
                    let client_error = err
                        .chain()
                        .any(|cause| matches!(cause.downcast_ref::<ureq::Error>(), Some(ureq::Error::StatusCode(code)) if (400..500).contains(code)));
                    if client_error || attempt == ATTEMPTS {
                        return Err(err);
                    }
                    self.out.warn(&format!(
                        "{url}: {err:#}; retrying ({attempt}/{})",
                        ATTEMPTS - 1
                    ));
                    std::thread::sleep(Duration::from_secs(2 * u64::from(attempt)));
                    attempt += 1;
                }
            }
        }
    }

    /// The tag of a GitHub repository's latest release, e.g. `v0.11.0`.
    pub fn github_latest_tag(&self, repository: &str) -> Result<String> {
        let release = self.github_release(repository, Track::Stable)?;
        match release["tag_name"].as_str() {
            Some(tag) if !tag.is_empty() => Ok(tag.to_string()),
            _ => bail!("no latest release found for {repository}"),
        }
    }

    /// A GitHub repository's newest release object. On the prerelease track, release candidates
    /// count too; the highest version wins rather than the newest date, because projects
    /// keep publishing patches for older lines.
    pub fn github_release(&self, repository: &str, track: Track) -> Result<Value> {
        if track == Track::Stable {
            return self.http_json(&format!(
                "https://api.github.com/repos/{repository}/releases/latest"
            ));
        }
        let releases = self.http_json(&format!(
            "https://api.github.com/repos/{repository}/releases?per_page=30"
        ))?;
        releases
            .as_array()
            .into_iter()
            .flatten()
            .filter(|release| {
                release["draft"] != true
                    && release["tag_name"]
                        .as_str()
                        .is_some_and(|tag| !tag.is_empty())
            })
            .max_by_key(|release| {
                release["tag_name"]
                    .as_str()
                    .and_then(|tag| tag.parse::<Version>().ok())
            })
            .cloned()
            .with_context(|| format!("no release found for {repository}"))
    }
}
