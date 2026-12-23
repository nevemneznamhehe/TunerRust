use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::Duration,
};

const CATEGORIES: &[&str] = &[
    "sponsor",
    "intro",
    "outro",
    "selfpromo",
    "interaction",
    "music_offtopic",
];
static SEGMENT_CACHE: OnceLock<Mutex<HashMap<String, Value>>> = OnceLock::new();

pub async fn get_segments(video_id: &Value) -> Result<Value, String> {
    let video_id = video_id.as_str().unwrap_or_default();
    if !valid_video_id(video_id) {
        return Ok(json!([]));
    }

    let cache = SEGMENT_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(segments) = cache
        .lock()
        .map_err(|_| "SponsorBlock cache lock was poisoned".to_string())?
        .get(video_id)
        .cloned()
    {
        return Ok(segments);
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(4))
        .user_agent("TuneRust/1.2")
        .build()
        .map_err(|error| format!("Could not create SponsorBlock client: {error}"))?;
    let response = client
        .get("https://sponsor.ajay.app/api/skipSegments")
        .query(&[
            ("videoID", video_id),
            (
                "categories",
                &serde_json::to_string(CATEGORIES).unwrap_or_default(),
            ),
        ])
        .send()
        .await
        .map_err(|error| format!("SponsorBlock request failed: {error}"))?;
    if response.status() == StatusCode::NOT_FOUND {
        let empty = json!([]);
        cache
            .lock()
            .map_err(|_| "SponsorBlock cache lock was poisoned".to_string())?
            .insert(video_id.to_string(), empty.clone());
        return Ok(empty);
    }
    let response = response
        .error_for_status()
        .map_err(|error| format!("SponsorBlock request failed: {error}"))?;
    let payload: Value = response
        .json()
        .await
        .map_err(|error| format!("SponsorBlock returned invalid JSON: {error}"))?;
    let segments = payload
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let bounds = item.get("segment")?.as_array()?;
            let start = bounds.first()?.as_f64()?;
            let end = bounds.get(1)?.as_f64()?;
            if !start.is_finite() || !end.is_finite() || end <= start {
                return None;
            }
            Some(json!({
                "start": start,
                "end": end,
                "category": item.get("category").and_then(Value::as_str).unwrap_or("sponsor")
            }))
        })
        .collect::<Vec<_>>();
    let segments = Value::Array(segments);
    cache
        .lock()
        .map_err(|_| "SponsorBlock cache lock was poisoned".to_string())?
        .insert(video_id.to_string(), segments.clone());
    Ok(segments)
}

fn valid_video_id(value: &str) -> bool {
    value.len() == 11
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::valid_video_id;

    #[test]
    fn accepts_only_eleven_character_video_ids() {
        assert!(valid_video_id("dQw4w9WgXcQ"));
        assert!(!valid_video_id("short"));
        assert!(!valid_video_id("dQw4w9WgXcQ!"));
    }
}
