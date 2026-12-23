use reqwest::Client;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    env,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const WEB_REMIX_VERSION: &str = "1.20250204.01.00";
const WEB_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const INNER_TUBE_BASE: &str = "https://music.youtube.com/youtubei/v1";

fn client_context() -> Value {
    json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": WEB_REMIX_VERSION,
            "hl": "en",
            "gl": "US"
        }
    })
}

fn client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(WEB_USER_AGENT)
        .build()
        .map_err(|error| format!("Could not create YouTube Music client: {error}"))
}

async fn post_inner_tube(endpoint: &str, body: &Value, user_agent: &str) -> Result<Value, String> {
    let url = if endpoint.starts_with("https://") {
        format!("{endpoint}?prettyPrint=false")
    } else {
        format!("{INNER_TUBE_BASE}/{endpoint}?prettyPrint=false")
    };
    let response = client()?
        .post(url)
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .header("Content-Type", "application/json")
        .header("User-Agent", user_agent)
        .json(body)
        .send()
        .await
        .map_err(|error| format!("YouTube Music request failed: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!("YouTube Music returned HTTP {status}: {body}"));
    }
    response
        .json()
        .await
        .map_err(|error| format!("YouTube Music returned invalid JSON: {error}"))
}

fn collect_renderers<'a>(node: &'a Value, results: &mut Vec<&'a Value>) {
    match node {
        Value::Array(items) => {
            for item in items {
                collect_renderers(item, results);
            }
        }
        Value::Object(items) => {
            if let Some(renderer) = items.get("musicResponsiveListItemRenderer") {
                results.push(renderer);
            }
            for item in items.values() {
                collect_renderers(item, results);
            }
        }
        _ => {}
    }
}

fn run_text(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_array)
        .map(|runs| {
            runs.iter()
                .filter_map(|run| run.get("text").and_then(Value::as_str))
                .collect::<String>()
                .trim()
                .to_string()
        })
        .unwrap_or_default()
}

fn parse_duration(value: &str) -> u64 {
    let parts: Vec<_> = value.trim().split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return 0;
    }
    let parsed: Option<Vec<u64>> = parts.iter().map(|part| part.parse().ok()).collect();
    let Some(parsed) = parsed else {
        return 0;
    };
    match parsed.as_slice() {
        [minutes, seconds] => minutes.saturating_mul(60).saturating_add(*seconds),
        [hours, minutes, seconds] => hours
            .saturating_mul(3600)
            .saturating_add(minutes.saturating_mul(60))
            .saturating_add(*seconds),
        _ => 0,
    }
}

fn clean_artist(value: &str) -> String {
    let value = value.trim();
    [" - Topic", " VEVO", " Official"]
        .iter()
        .find_map(|suffix| value.strip_suffix(suffix))
        .unwrap_or(value)
        .trim()
        .to_string()
}

fn thumbnail_url(value: Option<&Value>, video_id: Option<&str>) -> String {
    let raw = value
        .and_then(Value::as_array)
        .and_then(|items| items.last())
        .and_then(|item| item.get("url"))
        .and_then(Value::as_str);
    raw.map(str::to_string).unwrap_or_else(|| {
        video_id
            .map(|id| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
            .unwrap_or_default()
    })
}

fn parse_track(renderer: &Value, filter_duration: bool) -> Option<Value> {
    let columns = renderer.get("flexColumns")?.as_array()?;
    let title_runs = columns
        .first()?
        .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs");
    let title = run_text(title_runs);
    if title.is_empty() {
        return None;
    }

    let mut video_id = renderer
        .pointer("/playlistItemData/videoId")
        .and_then(Value::as_str)
        .or_else(|| {
            renderer
                .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        })
        .map(str::to_string);
    if video_id.is_none() {
        video_id = title_runs
            .and_then(Value::as_array)
            .and_then(|runs| {
                runs.iter().find_map(|run| {
                    run.pointer("/navigationEndpoint/watchEndpoint/videoId")
                        .and_then(Value::as_str)
                })
            })
            .map(str::to_string);
    }
    let video_id = video_id?;

    let mut parts: Vec<String> = columns
        .get(1)
        .and_then(|column| column.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
        .and_then(Value::as_array)
        .map(|runs| {
            runs.iter()
                .filter_map(|run| run.get("text").and_then(Value::as_str))
                .collect::<String>()
                .split('•')
                .map(str::trim)
                .filter(|part| {
                    !part.is_empty()
                        && !["Song", "Video", "EP", "Single", "Album"].contains(part)
                        && !part.split_whitespace().last().is_some_and(|last| {
                            ["plays", "views"].contains(&last.to_lowercase().as_str())
                        })
                })
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    let mut duration = parse_duration(&run_text(
        renderer.pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text/runs"),
    ));
    if duration == 0 {
        if let Some(last) = parts.last() {
            duration = parse_duration(last);
            if duration > 0 {
                parts.pop();
            }
        }
    }
    if filter_duration && duration > 700 {
        return None;
    }

    let thumbnail = thumbnail_url(
        renderer.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
        Some(&video_id),
    );
    let mut track = json!({
        "id": video_id,
        "title": title,
        "artist": clean_artist(parts.first().map(String::as_str).unwrap_or("YouTube Music")),
        "thumbnail": thumbnail,
        "duration": duration
    });
    if let Some(album) = parts.get(1).filter(|album| !album.is_empty()) {
        track["album"] = json!(album);
    }
    Some(track)
}

fn search_tracks_from_response(data: &Value, filter_duration: bool, limit: usize) -> Vec<Value> {
    let mut renderers = Vec::new();
    collect_renderers(data, &mut renderers);
    let mut seen = HashSet::new();
    renderers
        .into_iter()
        .filter_map(|renderer| parse_track(renderer, filter_duration))
        .filter(|track| {
            track["id"]
                .as_str()
                .is_some_and(|id| seen.insert(id.to_string()))
        })
        .take(limit)
        .collect()
}

async fn search_tracks(query: &str, limit: usize) -> Result<Vec<Value>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let data = post_inner_tube(
        "search",
        &json!({
            "context": client_context(),
            "query": query,
            "params": "EgWKAQIIAWoKEAMQBBAJEAoQBQ%3D%3D"
        }),
        WEB_USER_AGENT,
    )
    .await?;
    Ok(search_tracks_from_response(&data, true, limit))
}

async fn browse_tracks(browse_id: &str, limit: usize) -> Result<Vec<Value>, String> {
    let data = post_inner_tube(
        "browse",
        &json!({"context": client_context(), "browseId": browse_id}),
        WEB_USER_AGENT,
    )
    .await?;
    Ok(search_tracks_from_response(&data, true, limit))
}

pub async fn search(query: &Value) -> Result<Value, String> {
    let query = query.as_str().unwrap_or_default();
    Ok(Value::Array(search_tracks(query, 30).await?))
}

pub async fn search_collections(query: &Value, kind: &Value) -> Result<Value, String> {
    let query = query.as_str().unwrap_or_default().trim();
    let kind = kind.as_str().unwrap_or_default();
    if query.is_empty() {
        return Ok(json!([]));
    }
    let params = match kind {
        "album" => "EgWKAQIYAWoKEAMQBBAJEAoQBQ%3D%3D",
        "artist" => "EgWKAQIgAWoKEAMQBBAJEAoQBQ%3D%3D",
        "playlist" => "EgWKAQIoAWoKEAMQBBAJEAoQBQ%3D%3D",
        _ => return Err(format!("Unsupported YouTube Music search type: {kind}")),
    };
    let data = post_inner_tube(
        "search",
        &json!({"context": client_context(), "query": query, "params": params}),
        WEB_USER_AGENT,
    )
    .await?;
    let mut renderers = Vec::new();
    collect_renderers(&data, &mut renderers);
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    for renderer in renderers {
        let Some(id) = renderer
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .and_then(Value::as_str)
        else {
            continue;
        };
        if !seen.insert(id.to_string()) {
            continue;
        }
        let columns = renderer
            .get("flexColumns")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let title = columns
            .first()
            .and_then(|column| {
                column.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
            })
            .map(|runs| run_text(Some(runs)))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let subtitle = columns
            .get(1)
            .and_then(|column| {
                column.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
            })
            .map(|runs| run_text(Some(runs)))
            .unwrap_or_default();
        let thumbnail = thumbnail_url(
            renderer.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
            None,
        );
        results.push(json!({
            "id": id,
            "title": title,
            "subtitle": subtitle,
            "thumbnail": thumbnail,
            "kind": kind
        }));
        if results.len() == 24 {
            break;
        }
    }
    Ok(Value::Array(results))
}

fn parse_two_row_item(renderer: &Value) -> Option<Value> {
    let title = run_text(renderer.pointer("/title/runs"));
    if title.is_empty() {
        return None;
    }
    let subtitle = run_text(renderer.pointer("/subtitle/runs"))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let video_id = renderer
        .pointer("/navigationEndpoint/watchEndpoint/videoId")
        .and_then(Value::as_str)
        .or_else(|| {
            renderer
                .pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        });
    let browse_id = renderer
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str);
    let (id, kind) = if let Some(video_id) = video_id {
        (video_id, "song")
    } else if let Some(browse_id) = browse_id {
        let page_type = renderer
            .pointer("/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let kind = if page_type.contains("ALBUM") || browse_id.starts_with("MPRE") {
            "album"
        } else if page_type.contains("ARTIST") || browse_id.starts_with("UC") {
            "artist"
        } else {
            "playlist"
        };
        (browse_id, kind)
    } else {
        return None;
    };
    Some(json!({
        "id": id,
        "title": title,
        "subtitle": subtitle,
        "thumbnail": thumbnail_url(
            renderer.pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails"),
            video_id
        ),
        "kind": kind,
        "duration": 0
    }))
}

fn parse_home(data: &Value) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let section_list = data
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer")
        .or_else(|| data.pointer("/continuationContents/sectionListContinuation"));
    let Some(section_list) = section_list else {
        return (Vec::new(), Vec::new(), Vec::new());
    };

    let chips = section_list
        .pointer("/header/chipCloudRenderer/chips")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|chip| {
            let chip = chip.get("chipCloudChipRenderer")?;
            let label = run_text(chip.pointer("/text/runs"));
            let params = chip
                .pointer("/navigationEndpoint/browseEndpoint/params")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if label.is_empty() || params.is_empty() || label.eq_ignore_ascii_case("podcasts") {
                return None;
            }
            Some(json!({"label": label, "params": params}))
        })
        .collect();

    let mut shelves = Vec::new();
    let mut tracks = Vec::new();
    let mut seen_tracks = HashSet::new();
    for section in section_list
        .get("contents")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(carousel) = section.get("musicCarouselShelfRenderer") else {
            continue;
        };
        let title =
            run_text(carousel.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title/runs"));
        if title.is_empty() || title.to_lowercase().contains("podcast") {
            continue;
        }

        let mut items = Vec::new();
        for entry in carousel
            .get("contents")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(renderer) = entry.get("musicTwoRowItemRenderer") {
                if let Some(item) = parse_two_row_item(renderer) {
                    if item["kind"] == "song"
                        && item["id"]
                            .as_str()
                            .is_some_and(|id| seen_tracks.insert(id.to_string()))
                    {
                        tracks.push(json!({
                            "id": item["id"],
                            "title": item["title"],
                            "artist": item["subtitle"].as_str().unwrap_or("YouTube Music")
                                .split('•').next().unwrap_or("YouTube Music").trim(),
                            "thumbnail": item["thumbnail"],
                            "duration": 0
                        }));
                    }
                    items.push(item);
                }
            } else if let Some(renderer) = entry.get("musicResponsiveListItemRenderer") {
                if let Some(track) = parse_track(renderer, true) {
                    let id = track["id"].as_str().unwrap_or_default().to_string();
                    if seen_tracks.insert(id) {
                        items.push(json!({
                            "id": track["id"],
                            "title": track["title"],
                            "subtitle": track["artist"],
                            "thumbnail": track["thumbnail"],
                            "kind": "song",
                            "duration": track["duration"]
                        }));
                        tracks.push(track);
                    }
                }
            }
            if items.len() >= 16 {
                break;
            }
        }
        if !items.is_empty() {
            shelves.push(json!({"title": title, "items": items}));
        }
    }
    (chips, shelves, tracks)
}

pub async fn home_feed(mood_params: &Value) -> Result<Value, String> {
    let mood_params = mood_params.as_str().unwrap_or_default();
    let mut body = json!({"context": client_context(), "browseId": "FEmusic_home"});
    if !mood_params.is_empty() {
        body["params"] = json!(mood_params);
    }
    let home = post_inner_tube("browse", &body, WEB_USER_AGENT).await?;
    let (mut chips, mut shelves, mut tracks) = parse_home(&home);

    if mood_params.is_empty() {
        let explore_body = json!({"context": client_context(), "browseId": "FEmusic_explore"});
        match post_inner_tube("browse", &explore_body, WEB_USER_AGENT).await {
            Ok(explore) => {
                let (explore_chips, explore_shelves, explore_tracks) = parse_home(&explore);
                if chips.is_empty() {
                    chips = explore_chips;
                }
                shelves.extend(explore_shelves);
                let mut seen: HashSet<String> = tracks
                    .iter()
                    .filter_map(|track| track["id"].as_str().map(str::to_string))
                    .collect();
                tracks.extend(explore_tracks.into_iter().filter(|track| {
                    track["id"]
                        .as_str()
                        .is_some_and(|id| seen.insert(id.to_string()))
                }));
            }
            Err(error) => eprintln!("Could not load YouTube Music explore feed: {error}"),
        }
    }

    if tracks.len() < 10 {
        match category("trending").await {
            Ok(extra) => {
                let mut seen: HashSet<String> = tracks
                    .iter()
                    .filter_map(|track| track["id"].as_str().map(str::to_string))
                    .collect();
                tracks.extend(extra.into_iter().filter(|track| {
                    track["id"]
                        .as_str()
                        .is_some_and(|id| seen.insert(id.to_string()))
                }));
            }
            Err(error) if tracks.is_empty() => return Err(error),
            Err(error) => eprintln!("Could not supplement YouTube Music home feed: {error}"),
        }
    }

    shelves.truncate(8);
    tracks.truncate(30);
    Ok(json!({"chips": chips, "shelves": shelves, "tracks": tracks}))
}

pub async fn home() -> Result<Value, String> {
    let feed = home_feed(&Value::Null).await?;
    Ok(json!({"trending": feed["tracks"]}))
}

pub async fn category(category: &str) -> Result<Vec<Value>, String> {
    let category = category.trim();
    let playlists = match category {
        "trending" => Some("VLPL4fGSI1pDJn5kI81J1fYWK5eZRl1zJ5kM"),
        "global_top" => Some("VLPL4fGSI1pDJn6jXS_PEoN9oe32PUTrNwZ3"),
        _ => None,
    };
    let mut errors = Vec::new();
    if let Some(playlist_id) = playlists {
        match browse_tracks(playlist_id, 30).await {
            Ok(results) if !results.is_empty() => return Ok(results),
            Ok(_) => {}
            Err(error) => errors.push(error),
        }
    }
    let queries: &[&str] = match category {
        "trending" => &["trending hits official audio", "viral music hits songs"],
        "global_top" => &["top global hits songs", "billboard hot hits audio"],
        "hindi" => &["latest hindi songs bollywood", "top bollywood hits audio"],
        "mixes" => &["bollywood acoustic mix", "indie chill music mix"],
        "pop" => &["top pop hits music", "synth pop upbeat hits"],
        "lofi" => &["lofi chill beats study", "late night lofi hip hop"],
        "romantic" => &["romantic love songs acoustic", "soft romantic ballads"],
        "hiphop" => &["top hip hop rap hits", "melodic rap hits audio"],
        _ => return Err(format!("Unsupported YouTube Music category: {category}")),
    };
    for query in queries {
        match search_tracks(query, 30).await {
            Ok(results) if !results.is_empty() => return Ok(results),
            Ok(_) => {}
            Err(error) => errors.push(error),
        }
    }
    if errors.is_empty() {
        Ok(Vec::new())
    } else {
        Err(errors.join("; "))
    }
}

pub async fn collection_tracks(id: &Value) -> Result<Value, String> {
    let id = id
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| "YouTube Music collection id must be a non-empty string".to_string())?;
    Ok(Value::Array(browse_tracks(id, 100).await?))
}

pub async fn suggested_tracks(video_id: &Value) -> Result<Value, String> {
    let video_id = video_id.as_str().unwrap_or_default();
    if video_id.len() != 11
        || !video_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    {
        return Ok(json!([]));
    }
    let data = post_inner_tube(
        "next",
        &json!({
            "context": client_context(),
            "videoId": video_id,
            "playlistId": format!("RDAMVM{video_id}"),
            "isAudioOnly": true
        }),
        WEB_USER_AGENT,
    )
    .await?;
    let mut renderers = Vec::new();
    collect_panel_renderers(&data, &mut renderers);
    let mut seen = HashSet::from([video_id.to_string()]);
    let tracks = renderers
        .into_iter()
        .filter_map(parse_panel_track)
        .filter(|track| {
            track["id"]
                .as_str()
                .is_some_and(|id| seen.insert(id.to_string()))
        })
        .take(25)
        .collect();
    Ok(Value::Array(tracks))
}

fn collect_panel_renderers<'a>(node: &'a Value, results: &mut Vec<&'a Value>) {
    match node {
        Value::Array(items) => {
            for item in items {
                collect_panel_renderers(item, results);
            }
        }
        Value::Object(items) => {
            if let Some(renderer) = items.get("playlistPanelVideoRenderer") {
                results.push(renderer);
            }
            for item in items.values() {
                collect_panel_renderers(item, results);
            }
        }
        _ => {}
    }
}

fn parse_panel_track(renderer: &Value) -> Option<Value> {
    let id = renderer
        .get("videoId")
        .and_then(Value::as_str)
        .or_else(|| {
            renderer
                .pointer("/navigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        })?;
    let title = run_text(renderer.pointer("/title/runs"));
    if title.is_empty() {
        return None;
    }
    let artist = run_text(renderer.pointer("/longBylineText/runs"));
    let artist = if artist.is_empty() {
        run_text(renderer.pointer("/shortBylineText/runs"))
    } else {
        artist
    };
    Some(json!({
        "id": id,
        "title": title,
        "artist": clean_artist(artist.split('•').next().unwrap_or("YouTube Music")),
        "thumbnail": thumbnail_url(renderer.pointer("/thumbnail/thumbnails"), Some(id)),
        "duration": parse_duration(&run_text(renderer.pointer("/lengthText/runs")))
    }))
}

fn find_yt_dlp(resource_dir: &Path) -> Option<PathBuf> {
    let executable = if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };
    let mut candidates = vec![
        resource_dir.join("resources").join("bin").join(executable),
        resource_dir.join("bin").join(executable),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("bin")
            .join(executable),
    ];
    if let Some(path) = env::var_os("PATH") {
        candidates.extend(env::split_paths(&path).map(|directory| directory.join(executable)));
    }
    candidates.into_iter().find(|candidate| candidate.is_file())
}

fn parse_yt_dlp_output(stdout: &[u8]) -> Result<String, String> {
    String::from_utf8_lossy(stdout)
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("https://"))
        .map(str::to_string)
        .ok_or_else(|| "yt-dlp did not return a playable stream URL.".to_string())
}

fn hidden_command(executable: PathBuf) -> Command {
    let mut command = Command::new(executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

async fn resolve_with_yt_dlp(video_id: &str, resource_dir: &Path) -> Result<String, String> {
    let executable = find_yt_dlp(resource_dir).ok_or_else(|| {
        "The bundled yt-dlp helper is missing. Run `npm run dev` or `npm run build` to prepare it."
            .to_string()
    })?;
    let video_url = format!("https://www.youtube.com/watch?v={video_id}");
    let output = tauri::async_runtime::spawn_blocking(move || {
        hidden_command(executable)
            .args([
                "--no-playlist",
                "--format",
                "bestaudio[ext=m4a]/bestaudio[ext=webm]/bestaudio/best",
                "--get-url",
                "--quiet",
                "--socket-timeout",
                "15",
                "--retries",
                "1",
                "--extractor-retries",
                "1",
                &video_url,
            ])
            .output()
            .map_err(|error| format!("Could not start yt-dlp: {error}"))
    })
    .await
    .map_err(|error| format!("yt-dlp task failed: {error}"))??;
    if !output.status.success() {
        let details = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if details.is_empty() {
            format!("yt-dlp exited with status {}.", output.status)
        } else {
            format!("yt-dlp could not resolve this track: {details}")
        });
    }
    parse_yt_dlp_output(&output.stdout)
}

pub async fn stream_url(video_id: &Value, resource_dir: &Path) -> Result<Value, String> {
    let video_id = video_id
        .as_str()
        .filter(|id| {
            id.len() == 11
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        })
        .ok_or_else(|| "YouTube video id must be 11 valid characters".to_string())?;
    let player_clients = [
        (
            "ANDROID_VR",
            "com.google.android.apps.youtube.vr.oculus/1.56.21 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
            json!({
                "client": {
                    "clientName": "ANDROID_VR",
                    "clientVersion": "1.56.21",
                    "androidSdkVersion": 32,
                    "osName": "Android",
                    "osVersion": "12L"
                }
            }),
        ),
        (
            "IOS",
            "com.google.ios.youtube/19.29.1 (iPhone16,2; U; CPU iPhone OS 17_5_1 like Mac OS X;)",
            json!({
                "client": {
                    "clientName": "IOS",
                    "clientVersion": "19.29.1",
                    "deviceMake": "Apple",
                    "deviceModel": "iPhone16,2",
                    "osName": "iOS",
                    "osVersion": "17.5.1.21F90"
                }
            }),
        ),
    ];
    let mut errors = Vec::new();
    for (name, user_agent, context) in player_clients {
        let response = post_inner_tube(
            "https://www.youtube.com/youtubei/v1/player",
            &json!({"context": context, "videoId": video_id}),
            user_agent,
        )
        .await;
        let data = match response {
            Ok(data) => data,
            Err(error) => {
                errors.push(format!("{name}: {error}"));
                continue;
            }
        };
        let status = data
            .pointer("/playabilityStatus/status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !status.is_empty() && status != "OK" {
            let reason = data
                .pointer("/playabilityStatus/reason")
                .and_then(Value::as_str)
                .unwrap_or(status);
            errors.push(format!("{name}: {reason}"));
            continue;
        }
        let mut audio_formats: Vec<_> = data
            .pointer("/streamingData/adaptiveFormats")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|format| {
                format
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .is_some_and(|mime| mime.starts_with("audio/"))
                    && format.get("url").and_then(Value::as_str).is_some()
            })
            .collect();
        audio_formats.sort_by_key(|format| {
            std::cmp::Reverse(format.get("bitrate").and_then(Value::as_u64).unwrap_or(0))
        });
        let selected = audio_formats
            .iter()
            .find(|format| {
                format
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .is_some_and(|mime| mime.contains("audio/mp4"))
            })
            .or_else(|| audio_formats.first());
        if let Some(url) = selected
            .and_then(|format| format.get("url"))
            .and_then(Value::as_str)
        {
            return Ok(json!({"ok": true, "url": url}));
        }
        errors.push(format!(
            "{name}: direct audio URLs were unavailable; this format requires signature deciphering."
        ));
    }
    match resolve_with_yt_dlp(video_id, resource_dir).await {
        Ok(url) => Ok(json!({"ok": true, "url": url})),
        Err(error) => {
            errors.push(format!("yt-dlp fallback failed: {error}"));
            Err(errors.join("; "))
        }
    }
}

pub async fn account_status() -> Value {
    json!({"connected": false})
}

pub fn account_login() -> Value {
    json!({"ok": false, "error": "YouTube Music account sign-in is not implemented yet. Public search and playback do not require sign-in."})
}

#[cfg(test)]
mod tests {
    use super::{parse_duration, parse_track, parse_yt_dlp_output, search_tracks_from_response};
    use serde_json::json;

    #[test]
    fn parses_youtube_music_track_metadata() {
        let renderer = json!({
            "playlistItemData": {"videoId": "abcdefghijk"},
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {
                    "runs": [{"text": "Song title"}]
                }}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {
                    "runs": [{"text": "Artist"}, {"text": " • "}, {"text": "Blue Train"}]
                }}}
            ],
            "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": {"text": {
                "runs": [{"text": "3:45"}]
            }}}],
            "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {
                "thumbnails": [{"url": "https://example.test/cover.jpg"}]
            }}}
        });

        let track = parse_track(&renderer, true).unwrap();

        assert_eq!(track["id"], "abcdefghijk");
        assert_eq!(track["title"], "Song title");
        assert_eq!(track["artist"], "Artist");
        assert_eq!(track["album"], "Blue Train");
        assert_eq!(track["duration"], 225);
    }

    #[test]
    fn search_parser_deduplicates_results_and_filters_long_tracks() {
        let renderer = |id: &str, duration: &str| {
            json!({
                "playlistItemData": {"videoId": id},
                "flexColumns": [
                    {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": id}]}}},
                    {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Artist"}]}}}
                ],
                "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": {"text": {
                    "runs": [{"text": duration}]
                }}}]
            })
        };
        let data = json!({"items": [
            {"musicResponsiveListItemRenderer": renderer("abcdefghijk", "3:00")},
            {"musicResponsiveListItemRenderer": renderer("abcdefghijk", "3:00")},
            {"musicResponsiveListItemRenderer": renderer("lmnopqrstuv", "12:00")}
        ]});

        let tracks = search_tracks_from_response(&data, true, 30);

        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0]["id"], "abcdefghijk");
    }

    #[test]
    fn parses_minute_and_hour_durations() {
        assert_eq!(parse_duration("4:02"), 242);
        assert_eq!(parse_duration("1:02:03"), 3723);
        assert_eq!(parse_duration("not a time"), 0);
    }

    #[test]
    fn selects_stream_url_from_yt_dlp_output() {
        let output = b"warning: extractor message\nhttps://example.test/audio\n";
        assert_eq!(
            parse_yt_dlp_output(output).unwrap(),
            "https://example.test/audio"
        );
        assert!(parse_yt_dlp_output(b"").is_err());
    }
}
