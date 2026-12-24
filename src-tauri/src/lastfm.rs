use crate::storage::Store;
use reqwest::Client;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    env,
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const API_ENDPOINT: &str = "https://ws.audioscrobbler.com/2.0/";

#[derive(Clone)]
struct Session {
    username: String,
    key: String,
}

pub struct LastFmState {
    session: Mutex<Option<Session>>,
}

impl LastFmState {
    pub fn new(saved_session: Option<(String, String)>) -> Self {
        Self {
            session: Mutex::new(saved_session.map(|(username, key)| Session { username, key })),
        }
    }

    pub fn status(&self) -> Result<Value, String> {
        let session = self.session()?;
        Ok(json!({
            "ok": true,
            "configured": credentials().is_ok(),
            "connected": session.is_some(),
            "username": session.map(|session| session.username)
        }))
    }

    fn session(&self) -> Result<Option<Session>, String> {
        self.session
            .lock()
            .map(|session| session.clone())
            .map_err(|_| "Last.fm session lock was poisoned".to_string())
    }

    fn set_session(&self, session: Option<Session>) -> Result<(), String> {
        *self
            .session
            .lock()
            .map_err(|_| "Last.fm session lock was poisoned".to_string())? = session;
        Ok(())
    }
}

struct ApiCredentials {
    key: String,
    secret: String,
}

fn credentials() -> Result<ApiCredentials, String> {
    let key = env::var("LASTFM_API_KEY").unwrap_or_else(|_| {
        option_env!("LASTFM_API_KEY")
            .unwrap_or_default()
            .to_string()
    });
    let secret = env::var("LASTFM_SECRET")
        .unwrap_or_else(|_| option_env!("LASTFM_SECRET").unwrap_or_default().to_string());
    if key.trim().is_empty() || secret.trim().is_empty() {
        return Err(
            "Last.fm sign-in is not configured in this build. The app publisher must provide LASTFM_API_KEY and LASTFM_SECRET; users do not need to enter API credentials."
                .to_string(),
        );
    }
    Ok(ApiCredentials {
        key: key.trim().to_string(),
        secret: secret.trim().to_string(),
    })
}

pub async fn login(
    state: &LastFmState,
    store: &Store,
    username: &Value,
    password: &Value,
) -> Result<Value, String> {
    let username = required_text(username, "username")?;
    let password = password
        .as_str()
        .filter(|password| !password.is_empty())
        .ok_or_else(|| "Enter your Last.fm password.".to_string())?;
    let session = authenticate(&username, password).await?;
    store.save_preferences(&json!({
        "lastfmUsername": session.username,
        "lastfmSessionKey": session.key
    }))?;
    let username = session.username.clone();
    state.set_session(Some(session))?;
    Ok(json!({"ok": true, "connected": true, "username": username}))
}

pub fn logout(state: &LastFmState, store: &Store) -> Result<Value, String> {
    store.save_preferences(&json!({
        "lastfmUsername": "",
        "lastfmSessionKey": ""
    }))?;
    state.set_session(None)?;
    Ok(json!({"ok": true, "connected": false}))
}

pub async fn update_now_playing(state: &LastFmState, track: &Value) -> Result<Value, String> {
    let session = require_session(state)?;
    let credentials = credentials()?;
    let mut params = base_params("track.updateNowPlaying", &credentials, &session);
    add_track_fields(&mut params, track)?;
    signed_request(params, &credentials).await?;
    Ok(json!({"ok": true}))
}

pub async fn scrobble(state: &LastFmState, track: &Value) -> Result<Value, String> {
    let session = require_session(state)?;
    let credentials = credentials()?;
    let mut params = base_params("track.scrobble", &credentials, &session);
    add_track_fields(&mut params, track)?;
    let timestamp = track
        .get("timestamp")
        .and_then(Value::as_i64)
        .unwrap_or_else(current_timestamp);
    params.insert("timestamp[0]".to_string(), timestamp.to_string());
    signed_request(params, &credentials).await?;
    Ok(json!({"ok": true}))
}

async fn authenticate(username: &str, password: &str) -> Result<Session, String> {
    let credentials = credentials()?;
    let mut params = BTreeMap::new();
    params.insert("api_key".to_string(), credentials.key.clone());
    params.insert("method".to_string(), "auth.getMobileSession".to_string());
    params.insert("password".to_string(), password.to_string());
    params.insert("username".to_string(), username.to_string());
    let response = signed_request(params, &credentials).await?;
    parse_session_response(&response)
}

async fn signed_request(
    mut params: BTreeMap<String, String>,
    credentials: &ApiCredentials,
) -> Result<Value, String> {
    params.insert(
        "api_sig".to_string(),
        api_signature(&params, &credentials.secret),
    );
    params.insert("format".to_string(), "json".to_string());
    let client = Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(concat!("TuneRust/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| format!("Could not create Last.fm client: {error}"))?;
    let response = client
        .post(API_ENDPOINT)
        .form(&params)
        .send()
        .await
        .map_err(|error| format!("Could not contact Last.fm: {error}"))?;
    let status = response.status();
    let payload = response
        .json::<Value>()
        .await
        .map_err(|error| format!("Last.fm returned an invalid response: {error}"))?;
    if !status.is_success() {
        return Err(format!("Last.fm returned HTTP {status}."));
    }
    if let Some(error) = payload.get("error") {
        let message = payload
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("The request was rejected.");
        return Err(format!("Last.fm error {error}: {message}"));
    }
    Ok(payload)
}

fn api_signature(params: &BTreeMap<String, String>, secret: &str) -> String {
    let mut message = params
        .iter()
        .map(|(key, value)| format!("{key}{value}"))
        .collect::<String>();
    message.push_str(secret);
    format!("{:x}", md5::compute(message))
}

fn parse_session_response(payload: &Value) -> Result<Session, String> {
    let session = payload
        .get("session")
        .ok_or_else(|| "Last.fm did not return a session.".to_string())?;
    let username = session
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .ok_or_else(|| "Last.fm returned a session without a username.".to_string())?;
    let key = session
        .get("key")
        .and_then(Value::as_str)
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| "Last.fm returned a session without a session key.".to_string())?;
    Ok(Session {
        username: username.to_string(),
        key: key.to_string(),
    })
}

fn base_params(
    method: &str,
    credentials: &ApiCredentials,
    session: &Session,
) -> BTreeMap<String, String> {
    BTreeMap::from([
        ("api_key".to_string(), credentials.key.clone()),
        ("method".to_string(), method.to_string()),
        ("sk".to_string(), session.key.clone()),
    ])
}

fn add_track_fields(params: &mut BTreeMap<String, String>, track: &Value) -> Result<(), String> {
    let artist = required_text(track.get("artist").unwrap_or(&Value::Null), "artist")?;
    let title = required_text(track.get("track").unwrap_or(&Value::Null), "track title")?;
    let (artist_key, track_key) =
        if params.get("method").map(String::as_str) == Some("track.scrobble") {
            ("artist[0]", "track[0]")
        } else {
            ("artist", "track")
        };
    params.insert(artist_key.to_string(), artist);
    params.insert(track_key.to_string(), title);
    if let Some(album) = track
        .get("album")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
    {
        let key = if params.get("method").map(String::as_str) == Some("track.scrobble") {
            "album[0]"
        } else {
            "album"
        };
        params.insert(key.to_string(), album.to_string());
    }
    if let Some(duration) = track.get("duration").and_then(Value::as_u64) {
        let key = if params.get("method").map(String::as_str) == Some("track.scrobble") {
            "duration[0]"
        } else {
            "duration"
        };
        params.insert(key.to_string(), duration.to_string());
    }
    Ok(())
}

fn required_text(value: &Value, label: &str) -> Result<String, String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| format!("Last.fm {label} is required."))
}

fn require_session(state: &LastFmState) -> Result<Session, String> {
    state
        .session()?
        .ok_or_else(|| "Sign in to Last.fm before scrobbling.".to_string())
}

fn current_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{api_signature, parse_session_response};
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn signs_sorted_lastfm_parameters_with_the_app_secret() {
        let params = BTreeMap::from([
            ("username".to_string(), "alice".to_string()),
            ("password".to_string(), "secret-password".to_string()),
            ("api_key".to_string(), "key".to_string()),
            ("method".to_string(), "auth.getMobileSession".to_string()),
        ]);
        assert_eq!(
            api_signature(&params, "appsecret"),
            "f7115cc016b2b9925579519da974b0fc"
        );
    }

    #[test]
    fn parses_a_mobile_session_and_rejects_an_empty_key() {
        let session = parse_session_response(&json!({
            "session": {"name": "alice", "key": "session-key"}
        }))
        .unwrap();
        assert_eq!(session.username, "alice");
        assert_eq!(session.key, "session-key");

        assert!(parse_session_response(&json!({
            "session": {"name": "alice", "key": ""}
        }))
        .is_err());
    }
}
