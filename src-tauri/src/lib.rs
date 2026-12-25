mod discord;
#[cfg(test)]
#[allow(dead_code)]
mod iced_app;
mod lastfm;
mod library;
mod lyrics;
mod marketplace;
mod podcasts;
mod sponsorblock;
mod spotify;
mod storage;
mod updates;
mod ytmusic;

use serde_json::Value;
use tauri::{Manager, WebviewWindow};

#[tauri::command]
async fn backend_invoke(
    channel: String,
    args: Vec<Value>,
    window: WebviewWindow,
    store: tauri::State<'_, storage::Store>,
    lastfm_state: tauri::State<'_, lastfm::LastFmState>,
    spotify_state: tauri::State<'_, spotify::SpotifyState>,
    discord_state: tauri::State<'_, discord::DiscordState>,
) -> Result<Value, String> {
    match channel.as_str() {
        "player:play" => Ok(serde_json::json!({"ok": false, "fallback": true})),
        "player:pause"
        | "player:resume"
        | "player:stop"
        | "player:seek"
        | "player:setVolume"
        | "player:setSpeed"
        | "player:setNormalization"
        | "player:setEqualizer" => Ok(Value::Null),
        "player:getStatus" => Ok(serde_json::json!({
            "isPlaying": false,
            "position": 0,
            "duration": 0
        })),
        "player:downloadTrack" => Ok(serde_json::json!({
            "ok": false,
            "error": "Track downloads are not available in the Rust renderer yet."
        })),
        "window:minimize" => {
            window.minimize().map_err(|error| error.to_string())?;
            Ok(Value::Null)
        }
        "window:maximize" => {
            if window.is_maximized().map_err(|error| error.to_string())? {
                window.unmaximize().map_err(|error| error.to_string())?;
            } else {
                window.maximize().map_err(|error| error.to_string())?;
            }
            Ok(Value::Null)
        }
        "window:close" => {
            window.close().map_err(|error| error.to_string())?;
            Ok(Value::Null)
        }
        "storage:getState" => store.get_state(),
        "storage:toggleFavorite" => store.toggle_favorite(argument(&args, 0)?),
        "storage:createPlaylist" => store.create_playlist(argument(&args, 0)?),
        "storage:deletePlaylist" => store.delete_playlist(argument(&args, 0)?),
        "storage:addTrackToPlaylist" => {
            store.add_track_to_playlist(argument(&args, 0)?, argument(&args, 1)?)
        }
        "storage:removeTrackFromPlaylist" => {
            store.remove_track_from_playlist(argument(&args, 0)?, argument(&args, 1)?)
        }
        "storage:recordPlay" => store.record_play(argument(&args, 0)?),
        "storage:recordListeningTime" => {
            store.record_listening_time(argument(&args, 0)?, argument(&args, 1)?)
        }
        "storage:savePreferences" => store.save_preferences(argument(&args, 0)?),
        "storage:saveDirectories" => store.save_directories(argument(&args, 0)?),
        "scrobble:login" => {
            lastfm::login(
                &lastfm_state,
                &store,
                argument(&args, 0)?,
                argument(&args, 1)?,
            )
            .await
        }
        "scrobble:logout" => lastfm::logout(&lastfm_state, &store),
        "scrobble:getStatus" => lastfm_state.status(),
        "scrobble:nowPlaying" => {
            lastfm::update_now_playing(&lastfm_state, argument(&args, 0)?).await
        }
        "scrobble:scrobble" => lastfm::scrobble(&lastfm_state, argument(&args, 0)?).await,
        "spotify:getStatus" => spotify_state.status(),
        "spotify:login" => spotify::login(window.app_handle(), &spotify_state, &store).await,
        "spotify:loginOAuth" => {
            spotify::login_oauth(window.app_handle(), &spotify_state, &store).await
        }
        "spotify:connectManual" => {
            spotify::connect_manual(&spotify_state, &store, argument(&args, 0)?).await
        }
        "spotify:disconnect" => spotify::disconnect(&spotify_state, &store),
        "spotify:getLikedSongs" => {
            spotify::liked_songs(&spotify_state, &store, args.first(), args.get(1)).await
        }
        "spotify:getPlaylists" => spotify::playlists(&spotify_state, &store, args.first()).await,
        "spotify:getPlaylistTracks" => {
            spotify::playlist_tracks(&spotify_state, &store, argument(&args, 0)?).await
        }
        "spotify:resolveTrack" => {
            let resource_dir = window
                .app_handle()
                .path()
                .resource_dir()
                .map_err(|error| format!("Could not locate TuneRust resources: {error}"))?;
            spotify::resolve_track(argument(&args, 0)?, &resource_dir).await
        }
        "discord:getStatus" => Ok(discord::status()),
        "discord:setActivity" => discord::set_activity(&discord_state, argument(&args, 0)?),
        "app:checkUpdates" => updates::check().await,
        "stats:getRecap" => store.get_recap(argument(&args, 0)?, argument(&args, 1)?),
        "marketplace:getCatalog" => Ok(marketplace::catalog()),
        "marketplace:getInstalled" => store.get_installed_addons(),
        "marketplace:install" | "marketplace:uninstall" => {
            let id = argument(&args, 0)?
                .as_str()
                .ok_or_else(|| "Marketplace package id must be a string".to_string())?;
            let kind = argument(&args, 1)?
                .as_str()
                .ok_or_else(|| "Marketplace package kind must be a string".to_string())?;
            if !marketplace::supports(id, kind) {
                return Err(format!("Unsupported TuneRust marketplace package: {id}"));
            }
            store.set_addon_installed(id, kind, channel == "marketplace:install")
        }
        "lyrics:get" => lyrics::get(&args).await,
        "sponsorblock:getSegments" => sponsorblock::get_segments(argument(&args, 0)?).await,
        "ytmusic:search" => ytmusic::search(argument(&args, 0)?).await,
        "ytmusic:searchCollections" => {
            ytmusic::search_collections(argument(&args, 0)?, argument(&args, 1)?).await
        }
        "ytmusic:getStreamUrl" => {
            let resource_dir = window
                .app_handle()
                .path()
                .resource_dir()
                .map_err(|error| format!("Could not locate TuneRust resources: {error}"))?;
            ytmusic::stream_url(argument(&args, 0)?, &resource_dir).await
        }
        "ytmusic:getHome" => ytmusic::home().await,
        "ytmusic:getHomeFeed" => ytmusic::home_feed(argument(&args, 0)?).await,
        "ytmusic:getCategory" => {
            let category = argument(&args, 0)?
                .as_str()
                .ok_or_else(|| "YouTube Music category must be a string".to_string())?;
            Ok(Value::Array(ytmusic::category(category).await?))
        }
        "ytmusic:getArtist" | "ytmusic:getAlbum" | "ytmusic:getPlaylist" => {
            ytmusic::collection_tracks(argument(&args, 0)?).await
        }
        "ytmusic:getSuggested" => ytmusic::suggested_tracks(argument(&args, 0)?).await,
        "ytmusic:getAccountStatus" => Ok(ytmusic::account_status().await),
        "ytmusic:login" => Ok(ytmusic::account_login()),
        "ytmusic:logout" => Ok(serde_json::json!({"ok": true})),
        "podcasts:search" => podcasts::search(argument(&args, 0)?).await,
        "podcasts:getFeed" => podcasts::get_feed(argument(&args, 0)?).await,
        "podcasts:listSubscriptions" => store.get_podcast_subscriptions(),
        "podcasts:subscribe" => store.update_podcast_subscription(argument(&args, 0)?, true),
        "podcasts:unsubscribe" => store.update_podcast_subscription(argument(&args, 0)?, false),
        "library:scan" => library::scan(argument(&args, 0)?),
        "library:getMetadata" => library::metadata(argument(&args, 0)?),
        _ => Err(format!(
            "The Rust backend does not implement `{channel}` yet."
        )),
    }
}

fn argument(args: &[Value], index: usize) -> Result<&Value, String> {
    args.get(index)
        .ok_or_else(|| format!("Missing argument {index} for backend call"))
}

pub fn run() {
    run_tauri();
}

pub fn run_tauri() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_path = app
                .path()
                .app_data_dir()
                .map_err(|error| format!("Could not find app data directory: {error}"))?
                .join("library-data.json");
            let store = storage::Store::open(data_path)?;
            let lastfm_state = lastfm::LastFmState::new(store.get_lastfm_session()?);
            let spotify_state = spotify::SpotifyState::new(store.get_spotify_session()?)?;
            let discord_state = discord::DiscordState::new();
            app.manage(store);
            app.manage(lastfm_state);
            app.manage(spotify_state);
            app.manage(discord_state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![backend_invoke])
        .build(tauri::generate_context!())
        .expect("error while running TuneRust");

    app.run(|app_handle, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            app_handle.state::<discord::DiscordState>().shutdown();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::argument;
    use serde_json::json;

    #[test]
    fn missing_bridge_arguments_are_reported() {
        let error = argument(&[], 0).unwrap_err();
        assert_eq!(error, "Missing argument 0 for backend call");
    }

    #[test]
    fn bridge_arguments_keep_their_json_value() {
        let args = vec![json!({"id": "track-1"})];
        assert_eq!(argument(&args, 0).unwrap()["id"], "track-1");
    }
}
