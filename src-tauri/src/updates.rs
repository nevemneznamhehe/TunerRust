use reqwest::Client;
use semver::Version;
use serde_json::{json, Value};
use std::time::Duration;

const RELEASE_URL: &str = "https://api.github.com/repos/nevemneznamhehe/TunerRust/releases/latest";
const RELEASES_PAGE: &str = "https://github.com/nevemneznamhehe/TunerRust/releases";

pub async fn check() -> Result<Value, String> {
    let current_version = env!("CARGO_PKG_VERSION");
    let client = Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(format!("TuneRust/{current_version}"))
        .build()
        .map_err(|error| format!("Could not create update checker: {error}"))?;
    let response = client
        .get(RELEASE_URL)
        .send()
        .await
        .map_err(|error| format!("Could not check TuneRust releases: {error}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("Could not read the TuneRust release response: {error}"))?;
    if !status.is_success() {
        return Err(format!(
            "TuneRust release lookup returned HTTP {status}: {}",
            body.trim()
        ));
    }
    let release: Value = serde_json::from_str(&body)
        .map_err(|error| format!("TuneRust release response was invalid JSON: {error}"))?;
    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .filter(|tag| !tag.trim().is_empty())
        .ok_or_else(|| "Latest TuneRust release has no version tag.".to_string())?;
    let latest_version = tag.trim_start_matches(['v', 'V']);
    let current = Version::parse(current_version)
        .map_err(|error| format!("Current TuneRust version is invalid: {error}"))?;
    let latest = Version::parse(latest_version)
        .map_err(|error| format!("Latest TuneRust release tag is invalid: {error}"))?;
    let url = release
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or(RELEASES_PAGE);
    Ok(json!({
        "ok": true,
        "currentVersion": current_version,
        "latestVersion": latest.to_string(),
        "hasUpdate": latest > current,
        "url": url
    }))
}

#[cfg(test)]
mod tests {
    use semver::Version;

    #[test]
    fn release_versions_are_compared_semantically() {
        assert!(Version::parse("1.10.0").unwrap() > Version::parse("1.9.9").unwrap());
        assert!(Version::parse("1.2.0").unwrap() == Version::parse("1.2.0").unwrap());
    }
}
