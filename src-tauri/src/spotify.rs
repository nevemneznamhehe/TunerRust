use crate::{storage::Store, ytmusic};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::{Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use url::Url;
use uuid::Uuid;

const API_BASE: &str = "https://api.spotify.com/v1";
const WEB_TOKEN_URL: &str =
    "https://open.spotify.com/get_access_token?reason=transport&productType=web_player";
const REDIRECT_URI: &str = "http://127.0.0.1:43857/callback";
const CALLBACK_TIMEOUT: Duration = Duration::from_secs(180);
const SCOPES: &str =
    "user-read-private user-read-email user-library-read playlist-read-private playlist-read-collaborative";
const WEB_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
struct SpotifySession {
    access_token: Option<String>,
    refresh_token: Option<String>,
    sp_dc: Option<String>,
    expires_at: Option<u64>,
    user: Option<SpotifyUser>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
struct SpotifyUser {
    id: String,
    display_name: String,
    avatar_url: Option<String>,
    product: Option<String>,
}

pub struct SpotifyState {
    session: Mutex<SpotifySession>,
}

impl SpotifyState {
    pub fn new(saved_session: Value) -> Result<Self, String> {
        let session = serde_json::from_value(saved_session)
            .map_err(|error| format!("Could not load saved Spotify session: {error}"))?;
        Ok(Self {
            session: Mutex::new(session),
        })
    }

    fn snapshot(&self) -> Result<SpotifySession, String> {
        self.session
            .lock()
            .map(|session| session.clone())
            .map_err(|_| "Spotify session lock was poisoned".to_string())
    }

    fn set_session(&self, session: SpotifySession) -> Result<(), String> {
        *self
            .session
            .lock()
            .map_err(|_| "Spotify session lock was poisoned".to_string())? = session;
        Ok(())
    }

    pub fn status(&self) -> Result<Value, String> {
        let session = self.snapshot()?;
        let connected = session.refresh_token.is_some()
            || session.sp_dc.is_some()
            || session
                .expires_at
                .map(|expires_at| expires_at > now_millis())
                .unwrap_or(false);
        Ok(json!({
            "connected": connected,
            "configured": client_id().is_ok(),
            "user": session.user
        }))
    }
}

pub async fn login(app: &AppHandle, state: &SpotifyState, store: &Store) -> Result<Value, String> {
    let client_id = client_id()?;
    let listener = TcpListener::bind("127.0.0.1:43857")
        .map_err(|error| format!("Could not start Spotify's local sign-in callback: {error}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("Could not prepare Spotify's sign-in callback: {error}"))?;

    let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let expected_state = Uuid::new_v4().to_string();
    let auth_url = authorization_url(&client_id, &expected_state, &challenge)?;
    let cancelled = std::sync::Arc::new(AtomicBool::new(false));
    let callback_cancelled = cancelled.clone();
    let callback_state = expected_state.clone();
    let callback = tauri::async_runtime::spawn_blocking(move || {
        receive_callback(listener, &callback_state, &callback_cancelled)
    });

    if let Err(error) = app.opener().open_url(auth_url.to_string(), None::<&str>) {
        cancelled.store(true, Ordering::Relaxed);
        return Err(format!(
            "Could not open Spotify sign-in in your browser: {error}"
        ));
    }

    let code = callback
        .await
        .map_err(|error| format!("Spotify sign-in callback failed: {error}"))??;
    let token = exchange_code(&client_id, &code, &verifier).await?;
    let user = spotify_user(&token.access_token).await?;
    let session = SpotifySession {
        access_token: Some(token.access_token),
        refresh_token: token.refresh_token,
        sp_dc: None,
        expires_at: Some(now_millis().saturating_add(token.expires_in.saturating_mul(1000))),
        user: Some(user.clone()),
    };
    save_session(state, store, session)?;
    Ok(json!({"ok": true, "user": user}))
}

pub async fn connect_manual(
    state: &SpotifyState,
    store: &Store,
    raw_input: &Value,
) -> Result<Value, String> {
    let input = raw_input
        .as_str()
        .map(str::trim)
        .filter(|input| !input.is_empty())
        .ok_or_else(|| "Enter a Spotify access token or sp_dc cookie.".to_string())?;
    let bearer = input.strip_prefix("Bearer ").unwrap_or(input);
    let (access_token, refresh_cookie, expires_at) =
        if bearer.starts_with("BQ") && !input.starts_with("sp_dc=") {
            (bearer.to_string(), None, Some(now_millis() + 3_600_000))
        } else {
            let cookie = input.strip_prefix("sp_dc=").unwrap_or(input).trim();
            let token = web_player_token(cookie).await?;
            (
                token.access_token,
                Some(cookie.to_string()),
                Some(token.expires_at),
            )
        };
    let user = spotify_user(&access_token).await?;
    let session = SpotifySession {
        access_token: Some(access_token),
        refresh_token: None,
        sp_dc: refresh_cookie,
        expires_at,
        user: Some(user.clone()),
    };
    save_session(state, store, session)?;
    Ok(json!({"ok": true, "user": user}))
}

pub fn disconnect(state: &SpotifyState, store: &Store) -> Result<Value, String> {
    let session = SpotifySession::default();
    persist_session(store, &session)?;
    state.set_session(session)?;
    Ok(json!({"ok": true}))
}

pub async fn liked_songs(
    state: &SpotifyState,
    store: &Store,
    limit: Option<&Value>,
    offset: Option<&Value>,
) -> Result<Value, String> {
    let limit = limit.and_then(Value::as_u64).unwrap_or(50).clamp(1, 50);
    let offset = offset.and_then(Value::as_u64).unwrap_or(0);
    let url = format!("{API_BASE}/me/tracks?limit={limit}&offset={offset}");
    let tracks = fetch_track_pages(state, store, &url, 500, 50).await?;
    Ok(Value::Array(tracks))
}

pub async fn playlists(
    state: &SpotifyState,
    store: &Store,
    limit: Option<&Value>,
) -> Result<Value, String> {
    let limit = limit.and_then(Value::as_u64).unwrap_or(50).clamp(1, 50);
    let mut next = Some(format!("{API_BASE}/me/playlists?limit={limit}&offset=0"));
    let mut result = Vec::new();
    while let Some(url) = next {
        let page = spotify_get(state, store, &url).await?;
        for playlist in page["items"].as_array().into_iter().flatten() {
            let Some(id) = playlist["id"].as_str() else {
                continue;
            };
            result.push(json!({
                "id": id,
                "name": playlist["name"].as_str().unwrap_or("Untitled playlist"),
                "description": playlist["description"],
                "trackCount": playlist["tracks"]["total"].as_u64().unwrap_or(0),
                "thumbnail": playlist["images"].as_array()
                    .and_then(|images| images.first())
                    .and_then(|image| image["url"].as_str())
            }));
            if result.len() >= 500 {
                break;
            }
        }
        if result.len() >= 500 {
            break;
        }
        next = page["next"].as_str().map(str::to_string);
    }
    Ok(Value::Array(result))
}

pub async fn playlist_tracks(
    state: &SpotifyState,
    store: &Store,
    playlist_id: &Value,
) -> Result<Value, String> {
    let playlist_id = playlist_id
        .as_str()
        .filter(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        .ok_or_else(|| "Spotify playlist id is invalid.".to_string())?;
    let url = format!("{API_BASE}/playlists/{playlist_id}/tracks?limit=100");
    let tracks = fetch_track_pages(state, store, &url, 1000, 100).await?;
    Ok(Value::Array(tracks))
}

pub async fn resolve_track(track: &Value, resource_dir: &std::path::Path) -> Result<Value, String> {
    let title = required_text(track.get("title"), "track title")?;
    let artist = required_text(track.get("artist"), "artist")?;
    let search = ytmusic::search(&json!(format!("{artist} - {title} official audio"))).await?;
    let video_id = search
        .as_array()
        .and_then(|tracks| tracks.first())
        .and_then(|track| track.get("id"))
        .and_then(Value::as_str)
        .ok_or_else(|| "Could not match this Spotify track on YouTube Music.".to_string())?;
    let stream = ytmusic::stream_url(&json!(video_id), resource_dir).await?;
    let url = stream
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| "YouTube Music did not return a playable stream.".to_string())?;
    Ok(json!({"url": url, "id": video_id}))
}

async fn fetch_track_pages(
    state: &SpotifyState,
    store: &Store,
    initial_url: &str,
    max_tracks: usize,
    page_size: usize,
) -> Result<Vec<Value>, String> {
    let mut tracks = Vec::new();
    let mut next = Some(initial_url.to_string());
    while let Some(url) = next {
        if tracks.len() >= max_tracks {
            break;
        }
        let page = spotify_get(state, store, &url).await?;
        for item in page["items"].as_array().into_iter().flatten() {
            let track = item
                .get("track")
                .filter(|track| !track.is_null())
                .unwrap_or(item);
            if let Some(track) = normalize_track(track) {
                tracks.push(track);
                if tracks.len() >= max_tracks {
                    break;
                }
            }
        }
        next = page["next"].as_str().map(str::to_string);
        if tracks.len() >= max_tracks || page_size == 0 {
            break;
        }
    }
    Ok(tracks)
}

fn normalize_track(track: &Value) -> Option<Value> {
    let id = track.get("id")?.as_str()?;
    let title = track.get("name")?.as_str()?;
    let artists = track.get("artists")?.as_array()?;
    let artist = artists
        .iter()
        .filter_map(|artist| artist.get("name").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join(", ");
    if artist.is_empty() {
        return None;
    }
    Some(json!({
        "id": format!("spotify:{id}"),
        "title": title,
        "artist": artist,
        "album": track["album"]["name"],
        "duration": track["duration_ms"].as_u64().unwrap_or(0) / 1000,
        "thumbnail": track["album"]["images"].as_array()
            .and_then(|images| images.first())
            .and_then(|image| image["url"].as_str()),
        "source": "spotify"
    }))
}

async fn spotify_get(state: &SpotifyState, store: &Store, endpoint: &str) -> Result<Value, String> {
    let url = spotify_api_url(endpoint)?;
    let token = valid_access_token(state, store).await?;
    let response = http_client()?
        .get(url)
        .bearer_auth(token)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|error| format!("Could not contact Spotify: {error}"))?;
    response_json(response, "Spotify API").await
}

async fn valid_access_token(state: &SpotifyState, store: &Store) -> Result<String, String> {
    let mut session = state.snapshot()?;
    if let (Some(token), Some(expires_at)) = (&session.access_token, session.expires_at) {
        if expires_at > now_millis().saturating_add(60_000) {
            return Ok(token.clone());
        }
    }

    if let Some(refresh_token) = session.refresh_token.clone() {
        let (access_token, expires_in, refreshed_token) =
            refresh_oauth_token(&refresh_token).await?;
        session.access_token = Some(access_token.clone());
        session.expires_at = Some(now_millis().saturating_add(expires_in.saturating_mul(1000)));
        if let Some(refreshed_token) = refreshed_token {
            session.refresh_token = Some(refreshed_token);
        }
        persist_session(store, &session)?;
        state.set_session(session)?;
        return Ok(access_token);
    }

    if let Some(cookie) = session.sp_dc.clone() {
        let token = web_player_token(&cookie).await?;
        session.access_token = Some(token.access_token.clone());
        session.expires_at = Some(token.expires_at);
        persist_session(store, &session)?;
        state.set_session(session)?;
        return Ok(token.access_token);
    }

    Err("Spotify access token expired. Reconnect your Spotify account.".to_string())
}

async fn spotify_user(access_token: &str) -> Result<SpotifyUser, String> {
    let response = http_client()?
        .get(format!("{API_BASE}/me"))
        .bearer_auth(access_token)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|error| format!("Could not verify Spotify account: {error}"))?;
    let payload = response_json(response, "Spotify account verification").await?;
    let id = payload.get("id").and_then(Value::as_str).ok_or_else(|| {
        "Spotify did not return an account id. Check that the token is valid.".to_string()
    })?;
    Ok(SpotifyUser {
        id: id.to_string(),
        display_name: payload
            .get("display_name")
            .and_then(Value::as_str)
            .unwrap_or(id)
            .to_string(),
        avatar_url: payload
            .get("images")
            .and_then(Value::as_array)
            .and_then(|images| images.first())
            .and_then(|image| image.get("url"))
            .and_then(Value::as_str)
            .map(str::to_string),
        product: payload
            .get("product")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

struct AccessToken {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
}

async fn exchange_code(client_id: &str, code: &str, verifier: &str) -> Result<AccessToken, String> {
    let response = http_client()?
        .post("https://accounts.spotify.com/api/token")
        .form(&[
            ("client_id", client_id),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .map_err(|error| format!("Could not exchange Spotify authorization: {error}"))?;
    let payload = response_json(response, "Spotify sign-in").await?;
    let access_token = payload
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| "Spotify did not return an access token.".to_string())?;
    Ok(AccessToken {
        access_token: access_token.to_string(),
        expires_in: payload
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(3600),
        refresh_token: payload
            .get("refresh_token")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

async fn refresh_oauth_token(refresh_token: &str) -> Result<(String, u64, Option<String>), String> {
    let client_id = client_id()?;
    let response = http_client()?
        .post("https://accounts.spotify.com/api/token")
        .form(&[
            ("client_id", client_id.as_str()),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ])
        .send()
        .await
        .map_err(|error| format!("Could not refresh Spotify sign-in: {error}"))?;
    let payload = response_json(response, "Spotify token refresh").await?;
    let access_token = payload
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| "Spotify did not return a refreshed access token.".to_string())?;
    Ok((
        access_token.to_string(),
        payload
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(3600),
        payload
            .get("refresh_token")
            .and_then(Value::as_str)
            .map(str::to_string),
    ))
}

async fn web_player_token(cookie: &str) -> Result<WebPlayerToken, String> {
    if cookie.is_empty()
        || cookie.len() > 8192
        || cookie
            .chars()
            .any(|character| character.is_control() || character == ';')
    {
        return Err("Spotify sp_dc cookie is invalid.".to_string());
    }
    let response = http_client()?
        .get(WEB_TOKEN_URL)
        .header("User-Agent", WEB_USER_AGENT)
        .header("Origin", "https://open.spotify.com")
        .header("Referer", "https://open.spotify.com/")
        .header("Cookie", format!("sp_dc={cookie}"))
        .send()
        .await
        .map_err(|error| format!("Could not exchange the Spotify session cookie: {error}"))?;
    let payload = response_json(response, "Spotify web session").await?;
    if payload
        .get("isAnonymous")
        .and_then(Value::as_bool)
        .unwrap_or(true)
    {
        return Err("Spotify did not recognize the supplied sp_dc cookie.".to_string());
    }
    let access_token = payload
        .get("accessToken")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| "Spotify did not return a web session token.".to_string())?;
    let expires_at = payload
        .get("accessTokenExpirationTimestampMs")
        .and_then(Value::as_u64)
        .unwrap_or_else(|| now_millis() + 3600_000);
    Ok(WebPlayerToken {
        access_token: access_token.to_string(),
        expires_at,
    })
}

struct WebPlayerToken {
    access_token: String,
    expires_at: u64,
}

fn authorization_url(client_id: &str, state: &str, challenge: &str) -> Result<Url, String> {
    let mut url = Url::parse("https://accounts.spotify.com/authorize")
        .map_err(|error| format!("Could not create Spotify authorization URL: {error}"))?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", REDIRECT_URI)
        .append_pair("scope", SCOPES)
        .append_pair("state", state)
        .append_pair("code_challenge_method", "S256")
        .append_pair("code_challenge", challenge)
        .append_pair("show_dialog", "true");
    Ok(url)
}

fn receive_callback(
    listener: TcpListener,
    expected_state: &str,
    cancelled: &AtomicBool,
) -> Result<String, String> {
    let deadline = Instant::now() + CALLBACK_TIMEOUT;
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err("Spotify sign-in was cancelled.".to_string());
        }
        if Instant::now() >= deadline {
            return Err("Spotify sign-in timed out. Please try again.".to_string());
        }
        match listener.accept() {
            Ok((mut stream, address)) => {
                if !address.ip().is_loopback() {
                    respond_to_callback(&mut stream, false);
                    continue;
                }
                let request = read_request_line(&mut stream)?;
                let callback_url = Url::parse(&format!("http://127.0.0.1{request}"))
                    .map_err(|error| format!("Spotify returned an invalid callback: {error}"))?;
                if callback_url.path() != "/callback" {
                    respond_to_callback(&mut stream, false);
                    continue;
                }
                let callback_state = callback_url
                    .query_pairs()
                    .find(|(key, _)| key == "state")
                    .map(|(_, value)| value.to_string());
                if callback_state.as_deref() != Some(expected_state) {
                    respond_to_callback(&mut stream, false);
                    return Err("Spotify sign-in state did not match.".to_string());
                }
                if let Some(error) = callback_url
                    .query_pairs()
                    .find(|(key, _)| key == "error")
                    .map(|(_, value)| value.to_string())
                {
                    respond_to_callback(&mut stream, false);
                    return Err(format!("Spotify sign-in was denied: {error}"));
                }
                let code = callback_url
                    .query_pairs()
                    .find(|(key, _)| key == "code")
                    .map(|(_, value)| value.to_string())
                    .filter(|code| !code.is_empty())
                    .ok_or_else(|| "Spotify returned no authorization code.".to_string())?;
                respond_to_callback(&mut stream, true);
                return Ok(code);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
            }
            Err(error) => {
                return Err(format!(
                    "Could not receive Spotify sign-in response: {error}"
                ));
            }
        }
    }
}

fn read_request_line(stream: &mut TcpStream) -> Result<String, String> {
    let mut buffer = [0; 8192];
    let length = stream
        .read(&mut buffer)
        .map_err(|error| format!("Could not read Spotify sign-in response: {error}"))?;
    let request = String::from_utf8_lossy(&buffer[..length]);
    request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .map(str::to_string)
        .ok_or_else(|| "Spotify returned an empty sign-in response.".to_string())
}

fn respond_to_callback(stream: &mut TcpStream, success: bool) {
    let (title, message) = if success {
        (
            "Spotify connected",
            "You can close this browser tab and return to TuneRust.",
        )
    } else {
        (
            "Spotify sign-in failed",
            "Return to TuneRust and try connecting again.",
        )
    };
    let body = format!("<!doctype html><title>{title}</title><h1>{title}</h1><p>{message}</p>");
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(response.as_bytes());
}

async fn response_json(response: Response, operation: &str) -> Result<Value, String> {
    let status: StatusCode = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("{operation} response could not be read: {error}"))?;
    let payload: Value = serde_json::from_str(&body)
        .map_err(|error| format!("{operation} returned invalid JSON: {error}"))?;
    if !status.is_success() {
        let message = payload
            .get("error_description")
            .and_then(Value::as_str)
            .or_else(|| {
                payload
                    .get("error")
                    .and_then(|error| error.get("message"))
                    .and_then(Value::as_str)
            })
            .or_else(|| payload.get("error").and_then(Value::as_str))
            .unwrap_or("The request was rejected.");
        return Err(format!("{operation} failed (HTTP {status}): {message}"));
    }
    if let Some(error) = payload.get("error") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .or_else(|| error.as_str())
            .unwrap_or("The request was rejected.");
        return Err(format!("{operation} failed: {message}"));
    }
    Ok(payload)
}

fn spotify_api_url(endpoint: &str) -> Result<Url, String> {
    let url = if endpoint.starts_with("https://") {
        Url::parse(endpoint)
    } else {
        Url::parse(API_BASE).and_then(|base| base.join(endpoint))
    }
    .map_err(|error| format!("Spotify returned an invalid API URL: {error}"))?;
    if url.scheme() != "https" || url.host_str() != Some("api.spotify.com") {
        return Err("Spotify returned an unexpected API host.".to_string());
    }
    Ok(url)
}

fn client_id() -> Result<String, String> {
    let id = std::env::var("SPOTIFY_CLIENT_ID").unwrap_or_else(|_| {
        option_env!("SPOTIFY_CLIENT_ID")
            .unwrap_or_default()
            .to_string()
    });
    if id.trim().is_empty() {
        return Err(
            "Spotify Web Login is not configured. The app publisher must set SPOTIFY_CLIENT_ID; users can still connect with a valid access token or sp_dc cookie."
                .to_string(),
        );
    }
    Ok(id.trim().to_string())
}

fn http_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("TuneRust/1.2.0")
        .build()
        .map_err(|error| format!("Could not create Spotify client: {error}"))
}

fn save_session(
    state: &SpotifyState,
    store: &Store,
    session: SpotifySession,
) -> Result<(), String> {
    persist_session(store, &session)?;
    state.set_session(session)
}

fn persist_session(store: &Store, session: &SpotifySession) -> Result<(), String> {
    store.save_preferences(&json!({
        "spotifyAccessToken": session.access_token,
        "spotifyRefreshToken": session.refresh_token,
        "spotifySpDc": session.sp_dc,
        "spotifyTokenExpiresAt": session.expires_at,
        "spotifyUser": session.user
    }))?;
    Ok(())
}

fn required_text(value: Option<&Value>, label: &str) -> Result<String, String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| format!("Spotify {label} is required."))
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{normalize_track, spotify_api_url};
    use serde_json::json;

    #[test]
    fn spotify_track_response_maps_to_the_player_track_shape() {
        let track = normalize_track(&json!({
            "id": "123",
            "name": "Song",
            "artists": [{"name": "Artist"}],
            "album": {"name": "Album", "images": [{"url": "https://img.test/cover.jpg"}]},
            "duration_ms": 125000
        }))
        .unwrap();
        assert_eq!(track["id"], "spotify:123");
        assert_eq!(track["artist"], "Artist");
        assert_eq!(track["duration"], 125);
        assert_eq!(track["source"], "spotify");
    }

    #[test]
    fn pagination_does_not_allow_forwarding_tokens_to_other_hosts() {
        assert!(spotify_api_url("https://api.spotify.com/v1/me").is_ok());
        assert!(spotify_api_url("https://example.com/steal").is_err());
    }
}
