use discord_rich_presence::{
    activity::{self, ActivityType, Assets, Timestamps},
    DiscordIpc, DiscordIpcClient,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    env,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_TEXT_CHARS: usize = 128;
const MAX_IMAGE_URL_LEN: usize = 256;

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

pub struct DiscordState {
    client: Mutex<Option<DiscordIpcClient>>,
}

impl DiscordState {
    pub fn new() -> Self {
        Self {
            client: Mutex::new(None),
        }
    }

    pub fn shutdown(&self) {
        let Ok(mut guard) = self.client.lock() else {
            return;
        };
        if let Some(mut client) = guard.take() {
            let _ = client.clear_activity();
            let _ = client.recv();
            let _ = client.close();
        }
    }
}

fn non_empty_client_id(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
}

fn client_id() -> Option<String> {
    let runtime = env::var("DISCORD_CLIENT_ID").ok();
    non_empty_client_id(runtime.as_deref())
        .or_else(|| non_empty_client_id(option_env!("DISCORD_CLIENT_ID")))
}

fn format_presence_text(value: &str, fallback: &str, max_chars: usize) -> String {
    let trimmed = value.trim();
    let base = if trimmed.is_empty() { fallback } else { trimmed };
    let mut text: String = base.chars().take(max_chars).collect();
    // Discord rejects single-character details/state/large_text strings.
    if text.chars().count() == 1 && max_chars >= 2 {
        text.push('\u{200B}');
    }
    text
}

fn valid_large_image_url(thumbnail: Option<&str>) -> Option<&str> {
    thumbnail
        .map(str::trim)
        .filter(|url| url.starts_with("https://") && url.len() <= MAX_IMAGE_URL_LEN)
}

fn timestamp_range(now: i64, position: Option<f64>, duration: Option<f64>) -> Option<(i64, i64)> {
    let duration = duration
        .filter(|value| value.is_finite() && *value > 0.0)?
        .floor() as i64;
    if duration <= 0 {
        return None;
    }
    let position = position
        .filter(|value| value.is_finite())
        .unwrap_or_default()
        .max(0.0)
        .floor() as i64;
    let clamped_position = position.min(duration);
    let start = now.saturating_sub(clamped_position);
    Some((start, start.saturating_add(duration)))
}

fn check_ipc_response(response: &Value) -> Result<(), String> {
    if response.get("evt").and_then(Value::as_str) == Some("ERROR") {
        let message = response
            .pointer("/data/message")
            .and_then(Value::as_str)
            .unwrap_or("Discord rejected the Rich Presence update.");
        return Err(message.to_string());
    }
    Ok(())
}

fn send_and_check(
    client: &mut DiscordIpcClient,
    payload: Option<&ActivityPayload>,
) -> Result<(), String> {
    let write_result = if let Some(payload) = payload {
        let title = format_presence_text(&payload.title, "Unknown track", MAX_TEXT_CHARS);
        let artist = format_presence_text(&payload.artist, "Unknown artist", MAX_TEXT_CHARS);
        let album = format_presence_text(
            payload.album.as_deref().unwrap_or_default(),
            "TuneRust",
            MAX_TEXT_CHARS,
        );

        let mut assets = Assets::new().large_text(album);
        if let Some(thumbnail) = valid_large_image_url(payload.thumbnail.as_deref()) {
            assets = assets.large_image(thumbnail);
        }

        let mut activity = activity::Activity::new()
            .activity_type(ActivityType::Listening)
            .details(&title)
            .state(&artist)
            .assets(assets);

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            .min(i64::MAX as u64) as i64;
        if let Some((start, end)) = timestamp_range(now, payload.position, payload.duration) {
            activity = activity.timestamps(Timestamps::new().start(start).end(end));
        }

        client.set_activity(activity)
    } else {
        client.clear_activity()
    };

    write_result.map_err(|error| format!("Could not update Discord Rich Presence: {error}"))?;
    let (_, response) = client
        .recv()
        .map_err(|error| format!("Could not read Discord Rich Presence response: {error}"))?;
    check_ipc_response(&response)
}

fn connect_client(client_id: &str) -> Result<DiscordIpcClient, String> {
    let mut client = DiscordIpcClient::new(client_id);
    client
        .connect()
        .map_err(|error| format!("Could not connect to the Discord desktop client: {error}"))?;
    Ok(client)
}

pub fn status() -> Value {
    json!({ "configured": client_id().is_some() })
}

pub fn set_activity(state: &DiscordState, value: &Value) -> Result<Value, String> {
    let payload: Option<ActivityPayload> = serde_json::from_value(value.clone())
        .map_err(|error| format!("Invalid Discord activity payload: {error}"))?;
    let Some(client_id) = client_id() else {
        return Ok(json!({
            "ok": false,
            "configured": false,
            "error": "DISCORD_CLIENT_ID is not configured in this build."
        }));
    };

    let mut guard = state
        .client
        .lock()
        .map_err(|_| "Discord Rich Presence lock was poisoned".to_string())?;

    if payload.is_none() {
        if let Some(client) = guard.as_mut() {
            if send_and_check(client, None).is_err() {
                if let Some(mut stale) = guard.take() {
                    let _ = stale.close();
                }
            }
        }
        return Ok(json!({ "ok": true, "configured": true }));
    }

    if let Some(client) = guard.as_mut() {
        if send_and_check(client, payload.as_ref()).is_ok() {
            return Ok(json!({ "ok": true, "configured": true }));
        }
        // Pipe may be stale (e.g., Discord restarted); drop and reconnect once.
        if let Some(mut stale) = guard.take() {
            let _ = stale.close();
        }
    }

    let mut client = connect_client(&client_id)?;
    if let Err(error) = send_and_check(&mut client, payload.as_ref()) {
        let _ = client.close();
        return Err(error);
    }
    *guard = Some(client);

    Ok(json!({ "ok": true, "configured": true }))
}

#[cfg(test)]
mod tests {
    use super::{
        check_ipc_response, format_presence_text, non_empty_client_id, timestamp_range,
        valid_large_image_url, MAX_IMAGE_URL_LEN,
    };
    use serde_json::json;

    #[test]
    fn client_id_is_optional_and_trimmed() {
        assert_eq!(non_empty_client_id(None), None);
        assert_eq!(non_empty_client_id(Some("  ")), None);
        assert_eq!(non_empty_client_id(Some(" 123 ")), Some("123".to_string()));
    }

    #[test]
    fn presence_text_is_limited_by_unicode_characters_and_padded() {
        assert_eq!(
            format_presence_text(&"é".repeat(130), "fallback", 128),
            "é".repeat(128)
        );
        assert_eq!(format_presence_text("", "TuneRust", 128), "TuneRust");
        assert_eq!(format_presence_text("A", "fallback", 128), "A\u{200B}");
    }

    #[test]
    fn playback_timestamps_clamp_positions() {
        assert_eq!(
            timestamp_range(1000, Some(-5.0), Some(60.0)),
            Some((1000, 1060))
        );
        assert_eq!(
            timestamp_range(1000, Some(90.0), Some(60.0)),
            Some((940, 1000))
        );
        assert_eq!(timestamp_range(1000, Some(10.0), Some(0.0)), None);
    }

    #[test]
    fn large_image_url_requires_https_and_length_limit() {
        assert_eq!(valid_large_image_url(Some("http://example.com/a.jpg")), None);
        assert_eq!(
            valid_large_image_url(Some("https://example.com/a.jpg")),
            Some("https://example.com/a.jpg")
        );
        let too_long = format!("https://example.com/{}", "a".repeat(MAX_IMAGE_URL_LEN));
        assert_eq!(valid_large_image_url(Some(&too_long)), None);
    }

    #[test]
    fn ipc_error_event_is_reported() {
        assert!(check_ipc_response(&json!({ "evt": null })).is_ok());
        assert_eq!(
            check_ipc_response(&json!({
                "evt": "ERROR",
                "data": { "message": "Invalid Client ID" }
            }))
            .unwrap_err(),
            "Invalid Client ID"
        );
    }
}
