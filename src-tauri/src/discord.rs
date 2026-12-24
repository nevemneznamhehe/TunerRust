use discord_rich_presence::{
    activity::{self, ActivityType, Assets, Timestamps},
    DiscordIpc, DiscordIpcClient,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ActivityPayload {
    title: String,
    artist: String,
    album: Option<String>,
    thumbnail: Option<String>,
    duration: Option<f64>,
    position: Option<f64>,
}

fn non_empty_client_id(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|id| !id.is_empty())
}

fn client_id() -> Option<&'static str> {
    non_empty_client_id(option_env!("DISCORD_CLIENT_ID"))
}

fn limit_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

fn timestamp_range(now: i64, position: Option<f64>, duration: Option<f64>) -> Option<(i64, i64)> {
    let duration = duration
        .filter(|value| value.is_finite() && *value > 0.0)?
        .floor() as i64;
    let position = position
        .filter(|value| value.is_finite())
        .unwrap_or_default()
        .max(0.0)
        .floor() as i64;
    let start = now.saturating_sub(position);
    Some((start, start.saturating_add(duration)))
}

pub fn status() -> Value {
    json!({ "configured": client_id().is_some() })
}

pub fn set_activity(value: &Value) -> Result<Value, String> {
    let payload: Option<ActivityPayload> = serde_json::from_value(value.clone())
        .map_err(|error| format!("Invalid Discord activity payload: {error}"))?;
    let Some(client_id) = client_id() else {
        return Ok(json!({
            "ok": false,
            "configured": false,
            "error": "DISCORD_CLIENT_ID is not configured in this build."
        }));
    };

    let mut client = DiscordIpcClient::new(client_id);
    client
        .connect()
        .map_err(|error| format!("Could not connect to the Discord desktop client: {error}"))?;

    let update = if let Some(payload) = payload {
        let title = limit_chars(payload.title.trim(), 128);
        let artist = limit_chars(payload.artist.trim(), 128);
        let album = payload
            .album
            .as_deref()
            .filter(|album| !album.trim().is_empty())
            .map(|album| limit_chars(album.trim(), 128))
            .unwrap_or_else(|| "TuneRust".to_string());

        let mut assets = Assets::new().large_text(album);
        if let Some(thumbnail) = payload
            .thumbnail
            .as_deref()
            .filter(|thumbnail| thumbnail.starts_with("https://"))
        {
            assets = assets.large_image(thumbnail);
        }

        let mut activity = activity::Activity::new()
            .activity_type(ActivityType::Listening)
            .details(if title.is_empty() {
                "Unknown track"
            } else {
                &title
            })
            .state(if artist.is_empty() {
                "Unknown artist"
            } else {
                &artist
            })
            .assets(assets);

        if let Some((start, end)) = timestamp_range(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                .min(i64::MAX as u64) as i64,
            payload.position,
            payload.duration,
        ) {
            activity = activity.timestamps(Timestamps::new().start(start).end(end));
        }

        client.set_activity(activity)
    } else {
        client.clear_activity()
    };
    let close = client.close();

    update.map_err(|error| format!("Could not update Discord Rich Presence: {error}"))?;
    close.map_err(|error| format!("Could not close the Discord IPC connection: {error}"))?;

    Ok(json!({ "ok": true, "configured": true }))
}

#[cfg(test)]
mod tests {
    use super::{limit_chars, non_empty_client_id, timestamp_range};

    #[test]
    fn client_id_is_optional_and_trimmed() {
        assert_eq!(non_empty_client_id(None), None);
        assert_eq!(non_empty_client_id(Some("  ")), None);
        assert_eq!(non_empty_client_id(Some(" 123 ")), Some("123"));
    }

    #[test]
    fn presence_text_is_limited_by_unicode_characters() {
        assert_eq!(limit_chars(&"é".repeat(130), 128), "é".repeat(128));
    }

    #[test]
    fn playback_timestamps_clamp_negative_positions() {
        assert_eq!(
            timestamp_range(1000, Some(-5.0), Some(60.0)),
            Some((1000, 1060))
        );
        assert_eq!(timestamp_range(1000, Some(10.0), Some(0.0)), None);
    }
}
