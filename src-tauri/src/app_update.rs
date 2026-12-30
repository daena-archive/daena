use std::time::{Duration, SystemTime, UNIX_EPOCH};

use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::Manager;

use crate::settings::UpdateChannelPreference;

pub(crate) mod download;
pub(crate) mod install;

pub const DOWNLOAD_PAGE: &str = "https://github.com/daena-archive/daena/releases";
const RELEASES_URL: &str = "https://api.github.com/repos/daena-archive/daena/releases?per_page=100";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseChannel {
    Stable,
    Beta,
    Alpha,
}

impl ReleaseChannel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
            Self::Alpha => "alpha",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateCheck {
    pub current: String,
    pub latest: String,
    pub newer: bool,
    pub html_url: String,
    pub release_channel: String,
    pub latest_prerelease: bool,
    pub update_channel_preference: UpdateChannelPreference,
    #[serde(skip)]
    assets: Vec<ReleaseAsset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    download: Option<download::Availability>,
}

#[derive(Debug, Clone, Deserialize)]
struct ReleaseAsset {
    name: String,
    size: u64,
    state: String,
}

#[derive(Debug, Deserialize)]
pub struct GithubRelease {
    pub tag_name: String,
    pub draft: bool,
    pub prerelease: bool,
    pub html_url: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

pub fn allowed_external_url(url: &str) -> bool {
    url == "https://git-scm.com/downloads"
        || url.starts_with("https://git-scm.com/")
        || url == DOWNLOAD_PAGE
        || url.starts_with(&format!("{DOWNLOAD_PAGE}/"))
}

pub fn parse_version(raw: &str) -> Option<Version> {
    let trimmed = crate::version::normalize_override(raw)?;
    Version::parse(trimmed).ok()
}

fn release_channel(version: &Version) -> ReleaseChannel {
    match version.pre.as_str().split('.').next() {
        Some("") => ReleaseChannel::Stable,
        Some("beta" | "rc") => ReleaseChannel::Beta,
        _ => ReleaseChannel::Alpha,
    }
}

fn release_kind(release: &GithubRelease, version: &Version) -> ReleaseChannel {
    // A preview tag can be published as a regular GitHub release and vice versa.
    if release.prerelease && version.pre.is_empty() {
        ReleaseChannel::Alpha
    } else {
        release_channel(version)
    }
}

fn pick_best_release(
    releases: &[GithubRelease],
    channel: ReleaseChannel,
) -> Option<(&GithubRelease, Version)> {
    releases
        .iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let version = parse_version(&release.tag_name)?;
            let kind = release_kind(release, &version);
            match channel {
                ReleaseChannel::Stable if kind != ReleaseChannel::Stable => None,
                ReleaseChannel::Beta if kind == ReleaseChannel::Alpha => None,
                _ => Some((release, version)),
            }
        })
        .max_by(|(_, left), (_, right)| left.cmp_precedence(right))
}

fn compare_update(current: &Version, latest: &Version) -> bool {
    latest.cmp_precedence(current).is_gt()
}

fn evaluate_update(
    current: &Version,
    releases: &[GithubRelease],
    preference: UpdateChannelPreference,
    development_build: bool,
) -> Result<AppUpdateCheck, String> {
    if releases.iter().all(|release| release.draft) {
        return Err("No releases published yet.".into());
    }
    let mut channel = match preference {
        UpdateChannelPreference::Auto => release_channel(current),
        UpdateChannelPreference::Stable => ReleaseChannel::Stable,
        UpdateChannelPreference::Beta => ReleaseChannel::Beta,
        UpdateChannelPreference::Alpha => ReleaseChannel::Alpha,
    };
    // Untagged local builds use the next stable version from Cargo.toml.
    // Before the first stable release, Auto can still check its previews.
    let mut baseline = current.clone();
    if development_build
        && preference == UpdateChannelPreference::Auto
        && channel == ReleaseChannel::Stable
        && pick_best_release(releases, channel).is_none()
    {
        channel = if pick_best_release(releases, ReleaseChannel::Beta).is_some() {
            ReleaseChannel::Beta
        } else {
            ReleaseChannel::Alpha
        };
        baseline.pre = semver::Prerelease::new("alpha.0").unwrap();
    }

    let (release, latest) = pick_best_release(releases, channel)
        .ok_or_else(|| channel_empty_message(channel).to_string())?;
    Ok(AppUpdateCheck {
        current: current.to_string(),
        latest: release.tag_name.clone(),
        newer: compare_update(&baseline, &latest),
        html_url: release.html_url.clone(),
        release_channel: channel.as_str().to_string(),
        latest_prerelease: release.prerelease || !latest.pre.is_empty(),
        update_channel_preference: preference,
        assets: release.assets.clone(),
        download: None,
    })
}

fn channel_empty_message(channel: ReleaseChannel) -> &'static str {
    match channel {
        ReleaseChannel::Stable => "No stable releases published yet. Try Beta or Alpha.",
        ReleaseChannel::Beta => "No stable or beta releases published yet. Try Alpha.",
        ReleaseChannel::Alpha => "Could not read the latest version.",
    }
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum CheckError {
    Message(String),
    RateLimited {
        #[serde(rename = "retryAt")]
        retry_at: u64,
    },
}

impl From<String> for CheckError {
    fn from(message: String) -> Self {
        Self::Message(message)
    }
}

// GitHub expresses Retry-After as a delay and X-RateLimit-Reset as an epoch.
fn retry_at(headers: &reqwest::header::HeaderMap, now: u64) -> u64 {
    let seconds = |name: &str| headers.get(name)?.to_str().ok()?.parse::<u64>().ok();
    let reset = if seconds("x-ratelimit-remaining") == Some(0) {
        seconds("x-ratelimit-reset").unwrap_or_default()
    } else {
        0
    };
    let next = reset.max(now.saturating_add(seconds("retry-after").unwrap_or_default()));
    if next > now {
        next
    } else {
        now + 60
    }
}

fn check_update(preference: UpdateChannelPreference) -> Result<AppUpdateCheck, CheckError> {
    let current_version = parse_version(crate::version::current())
        .ok_or_else(|| "Current version is invalid.".to_string())?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Could not check for updates.".to_string())?;
    let response = client
        .get(RELEASES_URL)
        .header("User-Agent", "Daena-Archive")
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|error| {
            if error.is_timeout() {
                "The update check timed out. Try again."
            } else {
                "Could not reach GitHub. Check your internet connection and try again."
            }
            .to_string()
        })?;
    let status = response.status();
    if !status.is_success() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let headers = response.headers();
        let retry_at = retry_at(headers, now.as_secs());
        // A secondary limit can be reported only in the response message.
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS
            || status == reqwest::StatusCode::FORBIDDEN
                && (headers.contains_key("retry-after")
                    || headers
                        .get("x-ratelimit-remaining")
                        .is_some_and(|v| v == "0")
                    || response
                        .json::<serde_json::Value>()
                        .ok()
                        .is_some_and(|body| {
                            body["message"]
                                .as_str()
                                .is_some_and(|s| s.contains("rate limit"))
                        }))
        {
            return Err(CheckError::RateLimited { retry_at });
        }
        return Err(format!("GitHub returned {status}. Try again later.").into());
    }
    let releases: Vec<GithubRelease> = response
        .json()
        .map_err(|_| "Could not read GitHub's release list.".to_string())?;
    let development_build = cfg!(debug_assertions) && option_env!("DAENA_VERSION").is_none();
    evaluate_update(&current_version, &releases, preference, development_build).map_err(Into::into)
}

#[tauri::command]
pub async fn app_check_update(
    webview: tauri::Webview,
    downloads: tauri::State<'_, download::Downloads>,
    channel_preference: Option<UpdateChannelPreference>,
) -> Result<AppUpdateCheck, CheckError> {
    crate::require_settings_shell(&webview)?;
    let preference = channel_preference.unwrap_or_default();
    let id = downloads.begin_check(preference);
    let mut result = tauri::async_runtime::spawn_blocking(move || check_update(preference))
        .await
        .map_err(|_| "Could not check for updates.".to_string())??;
    if result.newer {
        result.download = downloads.offer(
            id,
            &result,
            download::installed_bundle(webview.app_handle()),
        );
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_honors_both_deadlines_and_falls_back_to_one_minute() {
        let mut headers = reqwest::header::HeaderMap::new();
        assert_eq!(retry_at(&headers, 100), 160);
        headers.insert("retry-after", "30".parse().unwrap());
        headers.insert("x-ratelimit-reset", "200".parse().unwrap());
        assert_eq!(retry_at(&headers, 100), 130);
        headers.insert("x-ratelimit-remaining", "0".parse().unwrap());
        assert_eq!(retry_at(&headers, 100), 200);
        let error = CheckError::RateLimited { retry_at: 200 };
        assert_eq!(serde_json::to_value(error).unwrap()["retryAt"], 200);
    }

    fn release(tag: &str, draft: bool) -> GithubRelease {
        GithubRelease {
            tag_name: tag.into(),
            draft,
            prerelease: false,
            html_url: format!("{DOWNLOAD_PAGE}/tag/{tag}"),
            assets: Vec::new(),
        }
    }

    #[test]
    #[ignore = "requires network access to the public GitHub release feed"]
    fn live_release_feed() {
        let result = check_update(UpdateChannelPreference::Alpha).unwrap();
        assert!(allowed_external_url(&result.html_url));
        assert_eq!(
            result.html_url,
            format!("{DOWNLOAD_PAGE}/tag/{}", result.latest)
        );
        println!("{result:?}");
    }

    #[test]
    fn parse_version_accepts_prefix_and_prerelease() {
        assert_eq!(
            parse_version("v0.1.0-alpha.1").map(|v| v.to_string()),
            Some("0.1.0-alpha.1".into())
        );
        assert_eq!(
            parse_version("0.2.0-beta.3").map(|v| v.to_string()),
            Some("0.2.0-beta.3".into())
        );
        assert!(parse_version("0.1").is_none());
    }

    #[test]
    fn release_channel_detects_prerelease_kind() {
        assert_eq!(
            release_channel(&parse_version("0.1.0").unwrap()),
            ReleaseChannel::Stable
        );
        assert_eq!(
            release_channel(&parse_version("0.1.0-beta.1").unwrap()),
            ReleaseChannel::Beta
        );
        assert_eq!(
            release_channel(&parse_version("0.1.0-alpha.2").unwrap()),
            ReleaseChannel::Alpha
        );
    }

    #[test]
    fn beta_prerelease_updates_within_same_core() {
        let current = parse_version("0.1.0-beta.1").unwrap();
        let latest = parse_version("0.1.0-beta.2").unwrap();
        assert!(compare_update(&current, &latest));
        assert!(!compare_update(&latest, &current));
    }

    #[test]
    fn stable_users_ignore_beta_tags_even_when_semver_is_higher() {
        let releases = [
            release("v0.3.0-beta.1", false),
            release("v0.2.1", false),
            release("v0.2.0", false),
        ];
        let picked = pick_best_release(&releases, ReleaseChannel::Stable).unwrap();
        assert_eq!(picked.1.to_string(), "0.2.1");
    }

    #[test]
    fn beta_users_get_beta_and_stable_but_not_alpha() {
        let releases = [
            release("v0.3.0-alpha.1", false),
            release("v0.2.0-beta.2", false),
            release("v0.2.0", false),
        ];
        let current = parse_version("0.2.0-beta.1").unwrap();
        let picked = pick_best_release(&releases, ReleaseChannel::Beta).unwrap();
        assert!(compare_update(&current, &picked.1));
        assert_eq!(picked.0.tag_name, "v0.2.0");

        let only_alpha = [release("v0.3.0-alpha.1", false)];
        assert!(pick_best_release(&only_alpha, ReleaseChannel::Beta).is_none());

        let beta_only = [
            release("v0.2.0-beta.1", false),
            release("v0.2.0-beta.2", false),
        ];
        let picked_beta = pick_best_release(&beta_only, ReleaseChannel::Beta).unwrap();
        assert_eq!(picked_beta.0.tag_name, "v0.2.0-beta.2");
    }

    #[test]
    fn alpha_users_consider_alpha_and_beta_prereleases() {
        let releases = [
            release("v0.2.0-beta.1", false),
            release("v0.2.0-alpha.3", false),
        ];
        let picked = pick_best_release(&releases, ReleaseChannel::Alpha).unwrap();
        assert_eq!(picked.0.tag_name, "v0.2.0-beta.1");
    }

    #[test]
    fn matching_prerelease_is_not_newer() {
        let current = parse_version("0.1.0-alpha.2").unwrap();
        let latest = parse_version("v0.1.0-alpha.2").unwrap();
        assert!(!compare_update(&current, &latest));
    }

    #[test]
    fn equal_versions_are_not_newer() {
        let current = parse_version("0.1.0").unwrap();
        let latest = parse_version("v0.1.0").unwrap();
        assert!(!compare_update(&current, &latest));
    }

    #[test]
    fn later_patch_is_newer() {
        assert!(compare_update(
            &parse_version("0.1.0").unwrap(),
            &parse_version("v0.1.1").unwrap()
        ));
        assert!(!compare_update(
            &parse_version("0.2.0").unwrap(),
            &parse_version("v0.1.9").unwrap()
        ));
    }

    #[test]
    fn allowlist_includes_releases_and_git() {
        assert!(allowed_external_url("https://git-scm.com/downloads"));
        assert!(allowed_external_url(DOWNLOAD_PAGE));
        assert!(allowed_external_url(&format!("{DOWNLOAD_PAGE}/tag/v0.1.0")));
        assert!(!allowed_external_url(
            "https://github.com/daena-archive/daena"
        ));
        assert!(!allowed_external_url("https://example.com"));
    }

    #[test]
    fn pick_best_skips_drafts() {
        let releases = [release("v0.2.0", true), release("v0.1.1", false)];
        assert_eq!(
            pick_best_release(&releases, ReleaseChannel::Stable)
                .unwrap()
                .0
                .tag_name,
            "v0.1.1"
        );
    }

    #[test]
    fn dev_stable_version_uses_alpha_releases_when_no_stable_tags_exist() {
        let releases = [
            release("v0.1.0-alpha.2", false),
            release("v0.1.0-alpha.1", false),
        ];
        let current = parse_version("0.1.0").unwrap();
        let result =
            evaluate_update(&current, &releases, UpdateChannelPreference::Auto, true).unwrap();
        assert_eq!(result.release_channel, "alpha");
        assert_eq!(result.latest, "v0.1.0-alpha.2");
        assert!(result.newer);
        assert!(
            evaluate_update(&current, &releases, UpdateChannelPreference::Stable, true).is_err()
        );
        assert!(
            evaluate_update(&current, &releases, UpdateChannelPreference::Auto, false).is_err()
        );
    }

    #[test]
    fn selecting_preview_channels_does_not_downgrade_a_stable_install() {
        let current = parse_version("0.1.0").unwrap();
        for preference in [
            UpdateChannelPreference::Beta,
            UpdateChannelPreference::Alpha,
        ] {
            for tag in ["v0.1.0-beta.2", "v0.1.0", "v0.1.0+build.3"] {
                let result =
                    evaluate_update(&current, &[release(tag, false)], preference, false).unwrap();
                assert!(!result.newer, "{preference:?} offered {tag}");
            }
            let result = evaluate_update(
                &current,
                &[release("v0.1.1-beta.1", false)],
                preference,
                false,
            )
            .unwrap();
            assert!(result.newer);
        }
    }

    #[test]
    fn auto_beta_does_not_switch_to_alpha() {
        let current = parse_version("0.1.0-beta.1").unwrap();
        let releases = [release("v0.2.0-alpha.1", false)];
        assert!(
            evaluate_update(&current, &releases, UpdateChannelPreference::Auto, false).is_err()
        );
    }

    #[test]
    fn stable_excludes_previews_marked_by_either_github_or_tag() {
        let releases = [
            GithubRelease {
                prerelease: true,
                ..release("v0.4.0", false)
            },
            release("v0.3.0-beta.2", false),
            release("v0.2.0", false),
            release("invalid", false),
        ];
        let current = parse_version("0.1.0").unwrap();
        let result =
            evaluate_update(&current, &releases, UpdateChannelPreference::Auto, false).unwrap();
        assert_eq!(result.latest, "v0.2.0");
        assert!(!result.latest_prerelease);
        let result =
            evaluate_update(&current, &releases, UpdateChannelPreference::Beta, false).unwrap();
        assert_eq!(result.latest, "v0.3.0-beta.2");
        assert!(result.latest_prerelease);
    }

    #[test]
    fn alpha_can_match_a_beta_release_and_returns_its_page() {
        let releases = [
            release("v0.1.0-alpha.6", false),
            release("v0.1.0-beta.2", false),
        ];
        let current = parse_version("0.1.0-alpha.6").unwrap();
        let result =
            evaluate_update(&current, &releases, UpdateChannelPreference::Auto, false).unwrap();
        assert_eq!(result.release_channel, "alpha");
        assert_eq!(result.html_url, releases[1].html_url);
        assert!(result.newer);
        assert_eq!(
            serde_json::to_value(result).unwrap()["updateChannelPreference"],
            "auto"
        );
    }
}
