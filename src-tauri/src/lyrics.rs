use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use std::time::Duration;

const LRCLIB_BASE: &str = "https://lrclib.net/api";

pub async fn get(args: &[Value]) -> Result<Value, String> {
    let title = args
        .first()
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    let artist = args
        .get(1)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    let duration = args.get(2).and_then(Value::as_f64).unwrap_or_default();
    if title.is_empty() || artist.is_empty() {
        return Ok(no_lyrics());
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("TuneRust/1.2")
        .build()
        .map_err(|error| format!("Could not create lyrics client: {error}"))?;

    let exact = fetch_exact(&client, title, artist, duration).await?;
    if let Some(lyrics) = &exact {
        if !lyrics["synced"].as_array().map_or(true, Vec::is_empty) {
            return Ok(lyrics.clone());
        }
    }

    if let Some(lyrics) = search(&client, title, artist, duration).await? {
        return Ok(lyrics);
    }
    if let Some(lyrics) = exact {
        return Ok(lyrics);
    }
    Ok(no_lyrics())
}

async fn fetch_exact(
    client: &Client,
    title: &str,
    artist: &str,
    duration: f64,
) -> Result<Option<Value>, String> {
    let mut request = client
        .get(format!("{LRCLIB_BASE}/get"))
        .query(&[("track_name", title), ("artist_name", artist)]);
    if duration > 0.0 {
        request = request.query(&[("duration", &duration.round().to_string())]);
    }
    let response = request
        .send()
        .await
        .map_err(|error| format!("LRCLib lookup failed: {error}"))?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let response = response
        .error_for_status()
        .map_err(|error| format!("LRCLib lookup failed: {error}"))?;
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("LRCLib returned invalid JSON: {error}"))?;
    Ok(from_lyrics_fields(
        body.get("syncedLyrics").and_then(Value::as_str),
        body.get("plainLyrics").and_then(Value::as_str),
    ))
}

async fn search(
    client: &Client,
    title: &str,
    artist: &str,
    duration: f64,
) -> Result<Option<Value>, String> {
    let response = client
        .get(format!("{LRCLIB_BASE}/search"))
        .query(&[("q", format!("{artist} {title}"))])
        .send()
        .await
        .map_err(|error| format!("LRCLib search failed: {error}"))?
        .error_for_status()
        .map_err(|error| format!("LRCLib search failed: {error}"))?;
    let results: Vec<Value> = response
        .json()
        .await
        .map_err(|error| format!("LRCLib returned invalid search results: {error}"))?;

    let best = results
        .iter()
        .filter(|result| result.get("syncedLyrics").and_then(Value::as_str).is_some())
        .min_by(|left, right| {
            duration_distance(left, duration).total_cmp(&duration_distance(right, duration))
        })
        .or_else(|| results.first());
    Ok(best.and_then(|result| {
        from_lyrics_fields(
            result.get("syncedLyrics").and_then(Value::as_str),
            result.get("plainLyrics").and_then(Value::as_str),
        )
    }))
}

fn duration_distance(result: &Value, target: f64) -> f64 {
    result
        .get("duration")
        .and_then(Value::as_f64)
        .map(|duration| (duration - target).abs())
        .unwrap_or(f64::MAX)
}

fn from_lyrics_fields(synced: Option<&str>, plain: Option<&str>) -> Option<Value> {
    let plain = plain.unwrap_or_default();
    if let Some(synced) = synced.filter(|lyrics| !lyrics.trim().is_empty()) {
        return Some(json!({
            "synced": parse_lrc(synced),
            "plain": plain,
            "source": "LRCLib Synced"
        }));
    }
    if !plain.trim().is_empty() {
        return Some(json!({
            "synced": [],
            "plain": plain,
            "source": "LRCLib Plain"
        }));
    }
    None
}

fn parse_lrc(input: &str) -> Vec<Value> {
    let mut lines = Vec::new();
    for line in input.lines() {
        let mut rest = line.trim();
        let mut timestamps = Vec::new();
        while let Some(after_open) = rest.strip_prefix('[') {
            let Some((stamp, remaining)) = after_open.split_once(']') else {
                break;
            };
            if let Some(time) = parse_timestamp(stamp) {
                timestamps.push(time);
                rest = remaining;
            } else {
                break;
            }
        }
        let text = rest.trim();
        if text.is_empty() {
            continue;
        }
        for time in timestamps {
            lines.push(json!({"time": time, "text": text}));
        }
    }
    lines.sort_by(|left, right| {
        left["time"]
            .as_f64()
            .unwrap_or_default()
            .total_cmp(&right["time"].as_f64().unwrap_or_default())
    });
    lines
}

fn parse_timestamp(value: &str) -> Option<f64> {
    let (minutes, seconds) = value.split_once(':')?;
    let minutes = minutes.parse::<u64>().ok()?;
    let seconds = seconds.parse::<f64>().ok()?;
    if !(0.0..60.0).contains(&seconds) {
        return None;
    }
    Some(minutes as f64 * 60.0 + seconds)
}

fn no_lyrics() -> Value {
    json!({"synced": [], "plain": "", "source": "none"})
}

#[cfg(test)]
mod tests {
    use super::{parse_lrc, parse_timestamp};

    #[test]
    fn parses_multiple_timestamps_and_sorts_lines() {
        let lines = parse_lrc("[00:02.50][00:03.00]second\n[00:01.00]first\n[ar:Artist]");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0]["time"], 1.0);
        assert_eq!(lines[0]["text"], "first");
        assert_eq!(lines[1]["time"], 2.5);
        assert_eq!(lines[2]["time"], 3.0);
    }

    #[test]
    fn rejects_invalid_timestamps() {
        assert_eq!(parse_timestamp("00:61.0"), None);
        assert_eq!(parse_timestamp("bad"), None);
    }
}
