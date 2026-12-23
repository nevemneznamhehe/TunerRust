mod iced_app;
mod library;
mod lyrics;
mod marketplace;
mod podcasts;
mod sponsorblock;
mod storage;

use serde_json::Value;
use tauri::{Manager, WebviewWindow};

#[tauri::command]
async fn backend_invoke(
    channel: String,
    args: Vec<Value>,
    window: WebviewWindow,
    store: tauri::State<'_, storage::Store>,
) -> Result<Value, String> {
    match channel.as_str() {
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
        "storage:savePreferences" => store.save_preferences(argument(&args, 0)?),
        "storage:saveDirectories" => store.save_directories(argument(&args, 0)?),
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
    iced_app::run();
}

pub fn run_tauri() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_path = app
                .path()
                .app_data_dir()
                .map_err(|error| format!("Could not find app data directory: {error}"))?
                .join("library-data.json");
            app.manage(storage::Store::open(data_path)?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![backend_invoke])
        .run(tauri::generate_context!())
        .expect("error while running TuneRust");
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
