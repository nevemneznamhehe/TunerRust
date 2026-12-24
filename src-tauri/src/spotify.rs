use crate::{storage::Store, ytmusic};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::{header::CONTENT_TYPE, Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Mutex,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{
    webview::{PageLoadEvent, WebviewWindowBuilder},
    AppHandle, Manager, WebviewUrl,
};
use tauri_plugin_opener::OpenerExt;
use url::Url;
use uuid::Uuid;

const API_BASE: &str = "https://api.spotify.com/v1";
const GRAPHQL_URL: &str = "https://api-partner.spotify.com/pathfinder/v2/query";
const GRAPHQL_LIBRARY_HASH: &str =
    "973e511ca44261fda7eebac8b653155e7caee3675abb4fb110cc1b8c78b091c3";
const GRAPHQL_PLAYLIST_HASH: &str =
    "346811f856fb0b7e4f6c59f8ebea78dd081c6e2fb01b77c954b26259d5fc6763";
const GRAPHQL_LIKED_HASH: &str = "087278b20b743578a6262c2b0b4bcd20d879c503cc359a2285baf083ef944240";
const WEB_TOKEN_URL: &str =
    "https://open.spotify.com/get_access_token?reason=transport&productType=web_player";
const REDIRECT_URI: &str = "http://127.0.0.1:43857/callback";
const CALLBACK_TIMEOUT: Duration = Duration::from_secs(180);
const WEB_PLAYER_INTERACTION_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_GRAPHQL_RETRIES: usize = 3;
const MAX_GRAPHQL_RETRY_WAIT: u64 = 15;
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
    const CALLBACK_PORT: u16 = 43858;

    let callback_state = Uuid::new_v4().to_string();
    let callback_path = format!("/tunerust-spotify-{}", Uuid::new_v4().simple());
    let callback_url = format!("http://127.0.0.1:{CALLBACK_PORT}{callback_path}");
    let serialized_callback_url = serde_json::to_string(&callback_url)
        .map_err(|error| format!("Could not prepare Spotify sign-in: {error}"))?;
    let serialized_state = serde_json::to_string(&callback_state)
        .map_err(|error| format!("Could not prepare Spotify sign-in: {error}"))?;
    let script = r#"
      (() => {
        if (window.location.hostname !== "open.spotify.com" || window.__tunerustSpotifyAuthStarted) return;
        window.__tunerustSpotifyAuthStarted = true;
        let completed = false;
        let lastDiagnostic = null;
        const originalFetch = window.fetch.bind(window);
        const finish = (result) => {
          if (completed) return;
          completed = true;
          const callback = new URL(__CALLBACK_URL__);
          callback.hash = new URLSearchParams({
            state: __CALLBACK_STATE__,
            result: JSON.stringify(result)
          }).toString();
          window.location.replace(callback.toString());
        };
        const acceptSuccessfulRequest = async (token, source, status, requestUrl, readProfile) => {
          if (completed || typeof token !== "string" || token.length < 30) return;
          if (status < 200 || status >= 300) {
            lastDiagnostic = `${requestUrl} returned HTTP ${status} while using the captured token`;
            return;
          }
          let user = { id: "spotify_web_player", displayName: "Spotify User" };
          try {
            const url = new URL(requestUrl, window.location.href);
            if (
              url.origin === "https://api.spotify.com"
              && url.pathname === "/v1/me"
              && readProfile
            ) {
              const profile = await readProfile();
              if (profile.id) {
                user = {
                  id: profile.id,
                  displayName: profile.display_name || profile.id,
                  avatarUrl: profile.images && profile.images[0] && profile.images[0].url,
                  product: profile.product
                };
              }
            }
          } catch {
            // A successful authenticated request is sufficient; profile data is optional.
          }
          finish({
            accessToken: token,
            expiresAt: Date.now() + 3600000,
            user,
            source
          });
        };

        const spotifyCredentialRequestUrl = (value) => {
          try {
            const url = new URL(value, window.location.href);
            return (
              (url.origin === "https://api.spotify.com" && url.pathname.startsWith("/v1/"))
              || url.origin === "https://spclient.wg.spotify.com"
            );
          } catch {
            return false;
          }
        };
        const bearerFromHeaders = (input, init) => {
          try {
            const headers = new Headers(input instanceof Request ? input.headers : undefined);
            if (init && init.headers) {
              new Headers(init.headers).forEach((value, key) => headers.set(key, value));
            }
            const authorization = headers.get("authorization") || "";
            return authorization.startsWith("Bearer ") ? authorization.slice(7) : null;
          } catch {
            return null;
          }
        };

        window.fetch = function(input, init) {
          const url = typeof input === "string" ? input : input && input.url;
          const token = bearerFromHeaders(input, init);
          if (window.location.hostname === "open.spotify.com" && spotifyCredentialRequestUrl(url) && token) {
            return originalFetch(input, init).then((response) => {
              void acceptSuccessfulRequest(
                token,
                "a Spotify browser API request",
                response.status,
                url,
                () => response.clone().json()
              );
              return response;
            });
          }
          return originalFetch(input, init);
        };

        const xhrDetails = new WeakMap();
        const originalXhrOpen = XMLHttpRequest.prototype.open;
        const originalXhrSetHeader = XMLHttpRequest.prototype.setRequestHeader;
        const originalXhrSend = XMLHttpRequest.prototype.send;
        XMLHttpRequest.prototype.open = function(method, url, ...args) {
          xhrDetails.set(this, { url: String(url), authorization: null });
          return originalXhrOpen.call(this, method, url, ...args);
        };
        XMLHttpRequest.prototype.setRequestHeader = function(name, value) {
          const details = xhrDetails.get(this);
          if (details && String(name).toLowerCase() === "authorization") {
            details.authorization = String(value);
          }
          return originalXhrSetHeader.call(this, name, value);
        };
        XMLHttpRequest.prototype.send = function(...args) {
          const details = xhrDetails.get(this);
          if (
            window.location.hostname === "open.spotify.com"
            && details
            && spotifyCredentialRequestUrl(details.url)
            && details.authorization
            && details.authorization.startsWith("Bearer ")
          ) {
            const token = details.authorization.slice(7);
            const requestUrl = details.url;
            this.addEventListener("loadend", () => {
              void acceptSuccessfulRequest(
                token,
                "a Spotify browser API request",
                this.status,
                requestUrl
              );
            }, { once: true });
          }
          return originalXhrSend.apply(this, args);
        };

        (async () => {
          try {
            const response = await originalFetch(
              "/get_access_token?reason=transport&productType=web_player",
              { credentials: "same-origin" }
            );
            const body = await response.text();
            const contentType = response.headers.get("content-type") || "unknown";
            if (!response.ok) {
              lastDiagnostic = `GET /get_access_token returned HTTP ${response.status} (${contentType})`;
              return;
            }
            const tokenPayload = JSON.parse(body);
            if (tokenPayload.accessToken && tokenPayload.isAnonymous === false) {
              lastDiagnostic = "Web Player returned a token; waiting for a successful authenticated Spotify API request";
            } else {
              lastDiagnostic = "The Web Player returned no signed-in access token";
            }
          } catch (error) {
            lastDiagnostic = `Web Player token check failed: ${String(error)}`;
          }
        })();

        setTimeout(() => {
          if (completed) return;
          const detail = lastDiagnostic ? ` Last token check: ${lastDiagnostic}.` : "";
          finish({
            error: `Spotify sign-in timed out before a Spotify API token could be verified. If your playlists are visible, open one in the Spotify window while TuneRust is waiting.${detail}`
          });
        }, 170000);
      })();
    "#
    .replace("__CALLBACK_URL__", &serialized_callback_url)
    .replace("__CALLBACK_STATE__", &serialized_state);
    let auth_url =
        Url::parse("https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F")
            .map_err(|error| format!("Could not create Spotify sign-in URL: {error}"))?;
    let window_label = format!("spotify-auth-{}", Uuid::new_v4().simple());
    let (sender, receiver) = mpsc::channel::<Result<Value, String>>();
    let expected_state = callback_state.clone();
    let expected_path = callback_path.clone();
    let callback_sender = sender.clone();
    let script_error_sender = sender.clone();
    let script_for_load = script.clone();
    let window =
        WebviewWindowBuilder::new(app, window_label.clone(), WebviewUrl::External(auth_url))
            .title("Connect to Spotify")
            .inner_size(560.0, 760.0)
            .on_navigation(move |url| {
                if let Some(result) =
                    parse_web_player_callback(url, &expected_state, &expected_path, CALLBACK_PORT)
                {
                    let _ = callback_sender.send(result);
                    return false;
                }
                true
            })
            .on_page_load(move |webview, payload| {
                if payload.event() == PageLoadEvent::Finished
                    && payload.url().host_str() == Some("open.spotify.com")
                {
                    if let Err(error) = webview.eval(&script_for_load) {
                        let _ = script_error_sender.send(Err(format!(
                    "Spotify sign-in failed at stage \"web-player script injection\": {error}"
                )));
                    }
                }
            })
            .build()
            .map_err(|error| format!("Could not open Spotify sign-in window: {error}"))?;

    let app_handle = app.clone();
    let callback_window_label = window_label;
    let callback_result = tauri::async_runtime::spawn_blocking(move || {
        let deadline = Instant::now() + WEB_PLAYER_INTERACTION_TIMEOUT;
        loop {
            match receiver.recv_timeout(Duration::from_millis(500)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("Spotify sign-in window closed before completing.".to_string())
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if app_handle
                        .get_webview_window(&callback_window_label)
                        .is_none()
                    {
                        return Err("Spotify sign-in window was closed.".to_string());
                    }
                    if Instant::now() >= deadline {
                        return Err("Spotify sign-in timed out.".to_string());
                    }
                }
            }
        }
    })
    .await
    .map_err(|error| format!("Spotify sign-in callback failed: {error}"))?;
    let _ = window.close();
    let callback_result = callback_result?;
    let access_token = required_text(
        callback_result.get("accessToken"),
        "Web Player access token",
    )?;
    let expires_at = callback_result
        .get("expiresAt")
        .and_then(Value::as_u64)
        .filter(|expires_at| *expires_at > now_millis())
        .unwrap_or_else(|| now_millis().saturating_add(3_600_000));
    let user: SpotifyUser = serde_json::from_value(
        callback_result
            .get("user")
            .cloned()
            .ok_or_else(|| "Spotify did not return account details.".to_string())?,
    )
    .map_err(|error| format!("Spotify account details were invalid: {error}"))?;
    if user.id.trim().is_empty() {
        return Err("Spotify did not return an account id.".to_string());
    }
    let session = SpotifySession {
        access_token: Some(access_token),
        refresh_token: None,
        sp_dc: None,
        expires_at: Some(expires_at),
        user: Some(user.clone()),
    };
    save_session(state, store, session)?;
    Ok(json!({"ok": true, "user": user}))
}

fn parse_web_player_callback(
    url: &Url,
    expected_state: &str,
    expected_path: &str,
    callback_port: u16,
) -> Option<Result<Value, String>> {
    if url.scheme() != "http"
        || url.host_str() != Some("127.0.0.1")
        || url.port() != Some(callback_port)
        || url.path() != expected_path
    {
        return None;
    }

    let mut received_state = None;
    let mut received_result = None;
    if let Some(fragment) = url.fragment() {
        for (key, value) in url::form_urlencoded::parse(fragment.as_bytes()) {
            match key.as_ref() {
                "state" => received_state = Some(value.into_owned()),
                "result" => received_result = Some(value.into_owned()),
                _ => {}
            }
        }
    }
    if received_state.as_deref() != Some(expected_state) {
        return Some(Err("Spotify sign-in state did not match.".to_string()));
    }

    Some(
        received_result
            .ok_or_else(|| "Spotify sign-in returned no result.".to_string())
            .and_then(|result| {
                serde_json::from_str::<Value>(&result)
                    .map_err(|error| format!("Spotify sign-in returned invalid data: {error}"))
            })
            .and_then(|result| {
                if let Some(error) = result.get("error").and_then(Value::as_str) {
                    Err(error.to_string())
                } else {
                    Ok(result)
                }
            }),
    )
}

pub async fn login_oauth(
    app: &AppHandle,
    state: &SpotifyState,
    store: &Store,
) -> Result<Value, String> {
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
    let mut offset = offset.and_then(Value::as_u64).unwrap_or(0);
    let mut tracks = Vec::new();
    loop {
        if tracks.len() >= 500 {
            break;
        }
        let variables = json!({"offset": offset, "limit": limit});
        let page = spotify_graphql(
            state,
            store,
            "fetchLibraryTracks",
            GRAPHQL_LIKED_HASH,
            variables,
        )
        .await?;
        let (page_tracks, count, total) = parse_gql_liked_tracks(&page)?;
        tracks.extend(page_tracks);
        offset = offset.saturating_add(count as u64);
        if count == 0 || count < limit as usize || offset >= total || tracks.len() >= 500 {
            break;
        }
    }
    Ok(Value::Array(tracks))
}

pub async fn playlists(
    state: &SpotifyState,
    store: &Store,
    limit: Option<&Value>,
) -> Result<Value, String> {
    let limit = limit.and_then(Value::as_u64).unwrap_or(50).clamp(1, 50);
    let mut offset = 0u64;
    let mut result = Vec::new();
    loop {
        if result.len() >= 500 {
            break;
        }
        let variables = json!({
            "filters": ["Playlists"],
            "order": null,
            "textFilter": "",
            "features": ["LIKED_SONGS", "YOUR_EPISODES_V2", "PRERELEASES", "EVENTS"],
            "limit": limit,
            "offset": offset,
            "flatten": true,
            "expandedFolders": [],
            "folderUri": null,
            "includeFoldersWhenFlattening": false
        });
        let page =
            spotify_graphql(state, store, "libraryV3", GRAPHQL_LIBRARY_HASH, variables).await?;
        let (mut page_playlists, count, total) = parse_gql_playlists(&page)?;
        for playlist in &mut page_playlists {
            if playlist.get("trackCount").and_then(Value::as_u64).is_none() {
                let playlist_id = playlist["id"].as_str().unwrap_or_default();
                match gql_playlist_track_count(state, store, playlist_id).await {
                    Ok(track_count) => playlist["trackCount"] = json!(track_count),
                    Err(error) => playlist["trackCountError"] = json!(error),
                }
            }
        }
        result.extend(page_playlists);
        offset = offset.saturating_add(count as u64);
        if count == 0 || count < limit as usize || offset >= total || result.len() >= 500 {
            break;
        }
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
    let mut offset = 0u64;
    let mut tracks = Vec::new();
    loop {
        if tracks.len() >= 1000 {
            break;
        }
        let page = gql_playlist_page(state, store, playlist_id, offset, 100).await?;
        let (page_tracks, count, total) = parse_gql_playlist_tracks(&page)?;
        tracks.extend(page_tracks);
        offset = offset.saturating_add(count as u64);
        if count == 0 || count < 100 || offset >= total || tracks.len() >= 1000 {
            break;
        }
    }
    Ok(Value::Array(tracks))
}

async fn gql_playlist_track_count(
    state: &SpotifyState,
    store: &Store,
    playlist_id: &str,
) -> Result<u64, String> {
    let page = gql_playlist_page(state, store, playlist_id, 0, 1).await?;
    let (_, _, total) = parse_gql_playlist_tracks(&page)?;
    Ok(total)
}

async fn gql_playlist_page(
    state: &SpotifyState,
    store: &Store,
    playlist_id: &str,
    offset: u64,
    limit: u64,
) -> Result<Value, String> {
    let variables = json!({
        "uri": format!("spotify:playlist:{playlist_id}"),
        "offset": offset,
        "limit": limit,
        "enableWatchFeedEntrypoint": false
    });
    spotify_graphql(
        state,
        store,
        "fetchPlaylist",
        GRAPHQL_PLAYLIST_HASH,
        variables,
    )
    .await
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

#[cfg(test)]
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

fn graphql_request_body(operation_name: &str, query_hash: &str, variables: Value) -> Value {
    json!({
        "operationName": operation_name,
        "variables": variables,
        "extensions": {
            "persistedQuery": {
                "version": 1,
                "sha256Hash": query_hash
            }
        }
    })
}

fn spotify_graphql_url() -> Result<Url, String> {
    let url = Url::parse(GRAPHQL_URL)
        .map_err(|error| format!("Could not create Spotify GraphQL URL: {error}"))?;
    if url.scheme() != "https" || url.host_str() != Some("api-partner.spotify.com") {
        return Err("Spotify returned an unexpected GraphQL host.".to_string());
    }
    Ok(url)
}

fn parse_gql_liked_tracks(payload: &Value) -> Result<(Vec<Value>, usize, u64), String> {
    let tracks_data = payload.pointer("/data/me/library/tracks").ok_or_else(|| {
        "Spotify liked songs response did not contain library tracks.".to_string()
    })?;
    let items = tracks_data
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            "Spotify liked songs response did not contain an items array.".to_string()
        })?;
    let mut tracks = Vec::new();
    for item in items {
        let Some(wrapper) = item.get("track") else {
            continue;
        };
        let Some(track_data) = wrapper.get("data") else {
            continue;
        };
        let uri = wrapper
            .get("_uri")
            .or_else(|| wrapper.get("uri"))
            .and_then(Value::as_str);
        if let Some(track) = normalize_gql_track(track_data, uri) {
            tracks.push(track);
        }
    }
    Ok((
        tracks,
        items.len(),
        tracks_data
            .get("totalCount")
            .and_then(Value::as_u64)
            .unwrap_or(0),
    ))
}

fn parse_gql_playlists(payload: &Value) -> Result<(Vec<Value>, usize, u64), String> {
    let library = payload
        .pointer("/data/me/libraryV3")
        .ok_or_else(|| "Spotify playlist response did not contain libraryV3.".to_string())?;
    let items = library
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| "Spotify playlist response did not contain an items array.".to_string())?;
    let mut playlists = Vec::new();
    for entry in items {
        let Some(wrapper) = entry.get("item") else {
            continue;
        };
        if wrapper.get("__typename").and_then(Value::as_str) != Some("PlaylistResponseWrapper") {
            continue;
        }
        let Some(data) = wrapper.get("data") else {
            continue;
        };
        let Some(uri) = wrapper.get("_uri").and_then(Value::as_str) else {
            continue;
        };
        let Some(id) = uri.rsplit(':').next().filter(|id| !id.is_empty()) else {
            continue;
        };
        let thumbnail = data
            .pointer("/images/items/0/sources/0/url")
            .and_then(Value::as_str);
        let track_count = data.pointer("/content/totalCount").and_then(Value::as_u64);
        playlists.push(json!({
            "id": id,
            "name": data.get("name").and_then(Value::as_str).unwrap_or("Untitled playlist"),
            "description": data.get("description"),
            "trackCount": track_count,
            "thumbnail": thumbnail
        }));
    }
    Ok((
        playlists,
        items.len(),
        library
            .get("totalCount")
            .and_then(Value::as_u64)
            .unwrap_or(0),
    ))
}

fn parse_gql_playlist_tracks(payload: &Value) -> Result<(Vec<Value>, usize, u64), String> {
    let content = payload
        .pointer("/data/playlistV2/content")
        .ok_or_else(|| "Spotify playlist response did not contain playlist content.".to_string())?;
    let items = content
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| "Spotify playlist response did not contain an items array.".to_string())?;
    let mut tracks = Vec::new();
    for entry in items {
        let Some(wrapper) = entry.get("itemV2") else {
            continue;
        };
        let Some(track_data) = wrapper.get("data") else {
            continue;
        };
        let uri = wrapper
            .get("_uri")
            .or_else(|| wrapper.get("uri"))
            .and_then(Value::as_str);
        if let Some(track) = normalize_gql_track(track_data, uri) {
            tracks.push(track);
        }
    }
    Ok((
        tracks,
        items.len(),
        content
            .get("totalCount")
            .and_then(Value::as_u64)
            .unwrap_or(0),
    ))
}

fn normalize_gql_track(track: &Value, uri_override: Option<&str>) -> Option<Value> {
    let uri = uri_override
        .or_else(|| track.get("uri").and_then(Value::as_str))
        .or_else(|| track.get("_uri").and_then(Value::as_str))?;
    if uri.starts_with("spotify:local:") {
        return None;
    }
    let id = uri.rsplit(':').next().filter(|id| !id.is_empty())?;
    let title = track.get("name")?.as_str()?;
    let artists = track
        .pointer("/artists/items")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|artist| {
            artist
                .pointer("/profile/name")
                .or_else(|| artist.get("name"))
                .and_then(Value::as_str)
        })
        .collect::<Vec<_>>()
        .join(", ");
    if artists.is_empty() {
        return None;
    }
    let album = track.get("albumOfTrack").or_else(|| track.get("album"));
    let album_name = album
        .and_then(|album| album.get("name"))
        .cloned()
        .unwrap_or(Value::Null);
    let thumbnail = album
        .and_then(|album| {
            album
                .pointer("/coverArt/sources/0/url")
                .or_else(|| album.pointer("/images/0/url"))
        })
        .and_then(Value::as_str);
    let duration_ms = track
        .pointer("/duration/totalMilliseconds")
        .and_then(Value::as_u64)
        .or_else(|| track.get("durationMs").and_then(Value::as_u64))
        .or_else(|| track.get("duration_ms").and_then(Value::as_u64))
        .unwrap_or(0);
    Some(json!({
        "id": format!("spotify:{id}"),
        "title": title,
        "artist": artists,
        "album": album_name,
        "duration": duration_ms / 1000,
        "thumbnail": thumbnail,
        "source": "spotify"
    }))
}

async fn spotify_graphql(
    state: &SpotifyState,
    store: &Store,
    operation_name: &str,
    query_hash: &str,
    variables: Value,
) -> Result<Value, String> {
    let url = spotify_graphql_url()?;
    let token = valid_access_token(state, store).await?;
    let operation = format!("Spotify {operation_name} GraphQL request");
    let body = graphql_request_body(operation_name, query_hash, variables);
    let client = http_client()?;

    for attempt in 0..MAX_GRAPHQL_RETRIES {
        let response = client
            .post(url.clone())
            .bearer_auth(&token)
            .header("Accept", "application/json")
            .header("User-Agent", WEB_USER_AGENT)
            .header("App-Platform", "WebPlayer")
            .header("Origin", "https://open.spotify.com")
            .header("Referer", "https://open.spotify.com/")
            .json(&body)
            .send()
            .await
            .map_err(|error| format!("Could not contact Spotify for {operation}: {error}"))?;

        if response.status() == StatusCode::PRECONDITION_FAILED {
            let body = response.text().await.unwrap_or_default();
            return Err(format!(
                "{operation} failed (HTTP 412): Spotify rejected the persisted query; its query hash may have changed. {}",
                body.trim().chars().take(180).collect::<String>()
            ));
        }

        if response.status() == StatusCode::UNAUTHORIZED {
            // Spotify token expired mid-request. Refresh once and retry the call.
            let fresh_token = match valid_access_token(state, store).await {
                Ok(token) => token,
                Err(error) => return Err(format!("{operation}: {error}")),
            };
            let response = client
                .post(url.clone())
                .bearer_auth(&fresh_token)
                .header("Accept", "application/json")
                .header("User-Agent", WEB_USER_AGENT)
                .header("App-Platform", "WebPlayer")
                .header("Origin", "https://open.spotify.com")
                .header("Referer", "https://open.spotify.com/")
                .json(&body)
                .send()
                .await
                .map_err(|error| format!("Could not contact Spotify for {operation}: {error}"))?;
            if response.status() == StatusCode::UNAUTHORIZED {
                return Err(format!(
                    "{operation} failed (HTTP 401): Spotify access token expired. Reconnect your Spotify account."
                ));
            }
            return parse_spotify_response(response, &operation).await;
        }

        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            let retry_after_header = response
                .headers()
                .get("Retry-After")
                .and_then(|value| value.to_str().ok())
                .map(str::to_string);
            let retry_after = match retry_after_header {
                Some(value) => match value.parse::<u64>() {
                    Ok(seconds) => Some(seconds),
                    Err(_) => {
                        let error = response_json(response, &operation)
                            .await
                            .err()
                            .unwrap_or_else(|| format!("{operation} was rate limited."));
                        return Err(format!(
                            "{error} Spotify supplied a non-numeric Retry-After value ({value}); not retrying automatically."
                        ));
                    }
                },
                None => None,
            };
            let wait_seconds = retry_after.unwrap_or(2 * (attempt as u64 + 1));
            if attempt + 1 >= MAX_GRAPHQL_RETRIES || wait_seconds > MAX_GRAPHQL_RETRY_WAIT {
                let error = response_json(response, &operation)
                    .await
                    .err()
                    .unwrap_or_else(|| format!("{operation} was rate limited."));
                return Err(match retry_after {
                    Some(seconds) => format!("{error} Spotify requested a retry after {seconds}s."),
                    None => error,
                });
            }
            drop(response);
            tauri::async_runtime::spawn_blocking(move || {
                thread::sleep(Duration::from_secs(wait_seconds))
            })
            .await
            .map_err(|error| format!("Spotify retry wait failed: {error}"))?;
            continue;
        }

        let payload = parse_spotify_response(response, &operation).await?;
        return Ok(payload);
    }

    Err(format!(
        "{operation} was rate limited after bounded retries."
    ))
}

async fn parse_spotify_response(response: Response, operation: &str) -> Result<Value, String> {
    let payload = response_json(response, &operation).await?;
    if let Some(message) = payload
        .get("errors")
        .and_then(Value::as_array)
        .and_then(|errors| errors.first())
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
    {
        Err(format!("{operation} failed: {message}"))
    } else {
        Ok(payload)
    }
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
    let url = spotify_api_url(&format!("{API_BASE}/me"))?;
    let response = http_client()?
        .get(url)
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
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("unknown")
        .to_string();
    let body = response
        .text()
        .await
        .map_err(|error| format!("{operation} response could not be read: {error}"))?;
    parse_response_body(status, &content_type, &body, operation)
}

fn parse_response_body(
    status: StatusCode,
    content_type: &str,
    body: &str,
    operation: &str,
) -> Result<Value, String> {
    let payload: Value = match serde_json::from_str(body) {
        Ok(payload) => payload,
        Err(_error) if !status.is_success() => {
            let preview: String = body.trim().chars().take(240).collect();
            let details = if preview.is_empty() {
                "The server returned an empty response.".to_string()
            } else {
                format!("Response: {preview}")
            };
            return Err(format!(
                "{operation} failed (HTTP {status}, content type {content_type}). {details}"
            ));
        }
        Err(error) => {
            return Err(format!(
                "{operation} returned invalid JSON (HTTP {status}, content type {content_type}): {error}"
            ));
        }
    };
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
        return Err(format!(
            "{operation} failed (HTTP {status}, content type {content_type}): {message}"
        ));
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
        .user_agent(concat!("TuneRust/", env!("CARGO_PKG_VERSION")))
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
    use super::{
        graphql_request_body, normalize_gql_track, normalize_track, parse_gql_liked_tracks,
        parse_gql_playlist_tracks, parse_gql_playlists, parse_response_body,
        parse_web_player_callback, spotify_api_url, spotify_graphql_url, GRAPHQL_LIBRARY_HASH,
        GRAPHQL_LIKED_HASH, GRAPHQL_PLAYLIST_HASH,
    };
    use reqwest::StatusCode;
    use serde_json::{json, Value};
    use url::Url;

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
    fn graphql_request_uses_the_persisted_query_format_and_expected_host() {
        let variables = json!({"limit": 50, "offset": 0});
        let body =
            graphql_request_body("fetchLibraryTracks", GRAPHQL_LIKED_HASH, variables.clone());
        assert_eq!(body["operationName"], "fetchLibraryTracks");
        assert_eq!(body["variables"], variables);
        assert_eq!(body["extensions"]["persistedQuery"]["version"], 1);
        assert_eq!(
            body["extensions"]["persistedQuery"]["sha256Hash"],
            GRAPHQL_LIKED_HASH
        );
        assert_eq!(
            spotify_graphql_url().unwrap().host_str(),
            Some("api-partner.spotify.com")
        );
        assert_eq!(GRAPHQL_LIBRARY_HASH.len(), 64);
        assert_eq!(GRAPHQL_PLAYLIST_HASH.len(), 64);
    }

    #[test]
    fn graphql_liked_tracks_parse_to_the_player_track_shape() {
        let payload = json!({
            "data": {"me": {"library": {"tracks": {
                "totalCount": 1,
                "items": [{
                    "track": {
                        "_uri": "spotify:track:track-id",
                        "data": {
                            "name": "Song",
                            "artists": {"items": [{"profile": {"name": "Artist"}}]},
                            "albumOfTrack": {
                                "name": "Album",
                                "coverArt": {"sources": [{"url": "https://img.test/cover.jpg"}]}
                            },
                            "duration": {"totalMilliseconds": 125000}
                        }
                    }
                }]
            }}}}
        });
        let (tracks, page_count, total) = parse_gql_liked_tracks(&payload).unwrap();
        assert_eq!(page_count, 1);
        assert_eq!(total, 1);
        assert_eq!(tracks[0]["id"], "spotify:track-id");
        assert_eq!(tracks[0]["title"], "Song");
        assert_eq!(tracks[0]["artist"], "Artist");
        assert_eq!(tracks[0]["album"], "Album");
        assert_eq!(tracks[0]["duration"], 125);
        assert_eq!(tracks[0]["thumbnail"], "https://img.test/cover.jpg");
    }

    #[test]
    fn graphql_playlist_responses_parse_list_and_track_pages() {
        let playlists_payload = json!({
            "data": {"me": {"libraryV3": {
                "totalCount": 1,
                "items": [{
                    "item": {
                        "__typename": "PlaylistResponseWrapper",
                        "_uri": "spotify:playlist:playlist-id",
                        "data": {
                            "name": "Favorites",
                            "description": "Saved",
                            "content": {"totalCount": 3},
                            "images": {"items": [{"sources": [{"url": "https://img.test/list.jpg"}]}]}
                        }
                    }
                }]
            }}}
        });
        let (playlists, playlist_count, total_playlists) =
            parse_gql_playlists(&playlists_payload).unwrap();
        assert_eq!(playlist_count, 1);
        assert_eq!(total_playlists, 1);
        assert_eq!(playlists[0]["id"], "playlist-id");
        assert_eq!(playlists[0]["name"], "Favorites");
        assert_eq!(playlists[0]["trackCount"], 3);
        assert_eq!(playlists[0]["thumbnail"], "https://img.test/list.jpg");

        let mut missing_count_payload = playlists_payload.clone();
        missing_count_payload
            .pointer_mut("/data/me/libraryV3/items/0/item/data")
            .and_then(Value::as_object_mut)
            .unwrap()
            .remove("content");
        let (playlists_without_counts, _, _) = parse_gql_playlists(&missing_count_payload).unwrap();
        assert!(playlists_without_counts[0]["trackCount"].is_null());

        let tracks_payload = json!({
            "data": {"playlistV2": {"content": {
                "totalCount": 1,
                "items": [{
                    "itemV2": {
                        "_uri": "spotify:track:track-id",
                        "data": {
                            "name": "Song",
                            "artists": {"items": [{"profile": {"name": "Artist"}}]},
                            "albumOfTrack": {"name": "Album"},
                            "duration": {"totalMilliseconds": 90000}
                        }
                    }
                }]
            }}}
        });
        let (tracks, track_count, total_tracks) =
            parse_gql_playlist_tracks(&tracks_payload).unwrap();
        assert_eq!(track_count, 1);
        assert_eq!(total_tracks, 1);
        assert_eq!(tracks[0]["id"], "spotify:track-id");
        assert_eq!(tracks[0]["artist"], "Artist");
    }

    #[test]
    fn graphql_track_parser_skips_local_tracks_and_accepts_uri_override() {
        let track = json!({
            "name": "Song",
            "artists": {"items": [{"profile": {"name": "Artist"}}]},
            "durationMs": 90000
        });
        assert!(normalize_gql_track(&track, Some("spotify:local:Artist:Song")).is_none());
        assert_eq!(
            normalize_gql_track(&track, Some("spotify:track:track-id")).unwrap()["id"],
            "spotify:track-id"
        );
    }

    #[test]
    fn pagination_does_not_allow_forwarding_tokens_to_other_hosts() {
        assert!(spotify_api_url("https://api.spotify.com/v1/me").is_ok());
        assert!(spotify_api_url("https://example.com/steal").is_err());
    }

    #[test]
    fn spotify_non_json_errors_report_status_and_response_type() {
        let error = parse_response_body(
            StatusCode::FORBIDDEN,
            "text/plain",
            "access is not enabled for this user",
            "Spotify account verification",
        )
        .unwrap_err();
        assert!(error.contains("HTTP 403"));
        assert!(error.contains("text/plain"));
        assert!(error.contains("access is not enabled for this user"));
    }

    #[test]
    fn web_player_callback_requires_the_expected_origin_path_and_state() {
        let valid = Url::parse(
            "http://127.0.0.1:43858/callback#state=expected&result=%7B%22accessToken%22%3A%22token%22%7D",
        )
        .unwrap();
        let result = parse_web_player_callback(&valid, "expected", "/callback", 43858)
            .unwrap()
            .unwrap();
        assert_eq!(result["accessToken"], "token");

        let invalid_state = parse_web_player_callback(&valid, "other", "/callback", 43858).unwrap();
        assert!(invalid_state.unwrap_err().contains("state did not match"));
        assert!(parse_web_player_callback(&valid, "expected", "/wrong", 43858).is_none());
    }
}
