//! The installed version beside the latest published release. Asked only when
//! the user opens the menu item; the request carries no user data.
use crate::i18n::{I18nCatalog, Locale, MsgKey};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/alanyoshida/KDEDive/releases/latest";
const INSTALLED: &str = env!("CARGO_PKG_VERSION");
const MAX_BYTES: usize = 64 * 1024;
const MAX_NOTES: usize = 1500;

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    published_at: Option<String>,
    body: Option<String>,
}

pub(super) async fn describe(locale: Locale) -> String {
    report(locale, latest().await)
}

async fn latest() -> Option<Release> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("KDEDive")
        .build()
        .ok()?;
    let mut response = client
        .get(LATEST)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).ok()
}

fn report(locale: Locale, release: Option<Release>) -> String {
    let l = I18nCatalog::new(locale);
    let mut text = format!("KDEDive\n{}: {INSTALLED}", l.text(MsgKey::VersionInstalled));
    let Some(release) = release else {
        text.push_str(&format!("\n\n{}", l.text(MsgKey::VersionUnavailable)));
        return text;
    };
    let version = release.tag_name.trim_start_matches('v');
    let date = release
        .published_at
        .as_deref()
        .and_then(|at| at.get(..10))
        .unwrap_or_default();
    text.push_str(&format!(
        "\n{}: {version} {date}",
        l.text(MsgKey::VersionLatest)
    ));
    if let Some(notes) = release
        .body
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        let mut short: String = notes.chars().take(MAX_NOTES).collect();
        if short.len() < notes.len() {
            short.push('…');
        }
        text.push_str(&format!("\n\n{}", short.replace('\r', "")));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_shows_both_versions_and_the_notes() {
        let release = Release {
            tag_name: "v9.9.0".into(),
            published_at: Some("2027-01-02T03:04:05Z".into()),
            body: Some("Notas".into()),
        };
        let text = report(Locale::PtBr, Some(release));
        assert!(text.contains(INSTALLED), "{text}");
        assert!(text.contains("9.9.0 2027-01-02"), "{text}");
        assert!(text.ends_with("Notas"), "{text}");
    }

    #[test]
    fn without_github_the_installed_version_still_shows() {
        let text = report(Locale::En, None);
        assert!(text.contains(INSTALLED), "{text}");
    }
}
