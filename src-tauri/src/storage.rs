use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub struct Store {
    path: PathBuf,
    data: Mutex<Value>,
}

impl Store {
    pub fn open(path: PathBuf) -> Result<Self, String> {
        let data = if path.exists() {
            let contents = fs::read_to_string(&path)
                .map_err(|error| format!("Could not read library data: {error}"))?;
            serde_json::from_str(&contents)
                .map_err(|error| format!("Could not parse library data: {error}"))?
        } else {
            default_data()
        };
        Ok(Self {
            path,
            data: Mutex::new(normalize(data)),
        })
    }

    pub fn get_state(&self) -> Result<Value, String> {
        self.data
            .lock()
            .map(|data| data.clone())
            .map_err(|_| "Library data lock was poisoned".to_string())
    }

    pub fn toggle_favorite(&self, track: &Value) -> Result<Value, String> {
        let id = string_field(track, "id")?;
        self.update(|data| {
            let favorites = array_mut(data, "favorites");
            if let Some(position) = favorites.iter().position(|item| item["id"] == id) {
                favorites.remove(position);
            } else {
                favorites.insert(0, track.clone());
            }
            Ok(Value::Array(favorites.clone()))
        })
    }

    pub fn create_playlist(&self, name: &Value) -> Result<Value, String> {
        let name = name.as_str().unwrap_or_default().trim().to_string();
        self.update(|data| {
            if name.is_empty() {
                return Ok(data["playlists"].clone());
            }
            let playlist = json!({
                "id": format!("pl-{}", Uuid::new_v4()),
                "name": name,
                "tracks": [],
                "createdAt": now_millis()
            });
            let playlists = array_mut(data, "playlists");
            playlists.insert(0, playlist);
            Ok(Value::Array(playlists.clone()))
        })
    }

    pub fn delete_playlist(&self, playlist_id: &Value) -> Result<Value, String> {
        let playlist_id = playlist_id.as_str().unwrap_or_default();
        self.update(|data| {
            let playlists = array_mut(data, "playlists");
            playlists.retain(|playlist| playlist["id"] != playlist_id);
            Ok(Value::Array(playlists.clone()))
        })
    }

    pub fn add_track_to_playlist(
        &self,
        playlist_id: &Value,
        track: &Value,
    ) -> Result<Value, String> {
        let playlist_id = playlist_id.as_str().unwrap_or_default();
        let track_id = string_field(track, "id")?;
        self.update(|data| {
            let playlists = array_mut(data, "playlists");
            let playlist = playlists
                .iter_mut()
                .find(|playlist| playlist["id"] == playlist_id)
                .ok_or_else(|| format!("Playlist `{playlist_id}` was not found"))?;
            let tracks = playlist["tracks"]
                .as_array_mut()
                .ok_or_else(|| "Playlist has invalid track data".to_string())?;
            if !tracks.iter().any(|item| item["id"] == track_id) {
                tracks.push(track.clone());
            }
            Ok(Value::Array(playlists.clone()))
        })
    }

    pub fn remove_track_from_playlist(
        &self,
        playlist_id: &Value,
        track_id: &Value,
    ) -> Result<Value, String> {
        let playlist_id = playlist_id.as_str().unwrap_or_default();
        let track_id = track_id.as_str().unwrap_or_default();
        self.update(|data| {
            let playlists = array_mut(data, "playlists");
            let playlist = playlists
                .iter_mut()
                .find(|playlist| playlist["id"] == playlist_id)
                .ok_or_else(|| format!("Playlist `{playlist_id}` was not found"))?;
            let tracks = playlist["tracks"]
                .as_array_mut()
                .ok_or_else(|| "Playlist has invalid track data".to_string())?;
            tracks.retain(|item| item["id"] != track_id);
            Ok(Value::Array(playlists.clone()))
        })
    }

    pub fn record_play(&self, track: &Value) -> Result<Value, String> {
        let id = string_field(track, "id")?;
        self.update(|data| {
            let play_stats = data["playStats"]
                .as_object_mut()
                .ok_or_else(|| "Listening statistics have invalid data".to_string())?;
            let stat = play_stats
                .entry(id)
                .or_insert_with(|| json!({"track": track, "playCount": 0, "lastPlayedAt": 0}));
            stat["track"] = track.clone();
            stat["playCount"] = json!(stat["playCount"].as_u64().unwrap_or(0) + 1);
            stat["lastPlayedAt"] = json!(now_millis());

            let history = array_mut(data, "history");
            history.retain(|item| item["id"] != track["id"]);
            history.insert(0, track.clone());
            history.truncate(30);
            let listened = data["totalListeningSeconds"].as_f64().unwrap_or(0.0)
                + track["duration"].as_f64().unwrap_or(0.0);
            data["totalListeningSeconds"] = json!(listened);
            Ok(Value::Null)
        })
    }

    pub fn save_preferences(&self, preferences: &Value) -> Result<Value, String> {
        let preferences = preferences
            .as_object()
            .ok_or_else(|| "Preferences must be an object".to_string())?
            .clone();
        self.update(|data| {
            let current = data["preferences"]
                .as_object_mut()
                .ok_or_else(|| "Preferences have invalid data".to_string())?;
            current.extend(preferences);
            Ok(Value::Null)
        })
    }

    pub fn save_directories(&self, directories: &Value) -> Result<Value, String> {
        let directories = directories
            .as_array()
            .ok_or_else(|| "Directories must be an array".to_string())?
            .clone();
        self.update(|data| {
            data["localDirectories"] = Value::Array(directories);
            Ok(Value::Null)
        })
    }

    pub fn get_podcast_subscriptions(&self) -> Result<Value, String> {
        let data = self
            .data
            .lock()
            .map_err(|_| "Library data lock was poisoned".to_string())?;
        Ok(data["podcastSubscriptions"].clone())
    }

    pub fn update_podcast_subscription(
        &self,
        show: &Value,
        subscribe: bool,
    ) -> Result<Value, String> {
        let feed_url = show
            .as_str()
            .or_else(|| show.get("feedUrl").and_then(Value::as_str))
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "Podcast subscription is missing a feed URL".to_string())?;
        self.update(|data| {
            let subscriptions = array_mut(data, "podcastSubscriptions");
            if subscribe {
                if !subscriptions
                    .iter()
                    .any(|item| item["feedUrl"].as_str() == Some(feed_url))
                {
                    if !show.is_object() {
                        return Err("Podcast subscription must be an object".to_string());
                    }
                    subscriptions.insert(0, show.clone());
                }
            } else {
                subscriptions.retain(|item| item["feedUrl"].as_str() != Some(feed_url));
            }
            Ok(Value::Array(subscriptions.clone()))
        })
    }

    pub fn get_installed_addons(&self) -> Result<Value, String> {
        let data = self
            .data
            .lock()
            .map_err(|_| "Library data lock was poisoned".to_string())?;
        Ok(json!({
            "themes": data["installedThemes"],
            "extensions": data["installedExtensions"]
        }))
    }

    pub fn set_addon_installed(
        &self,
        id: &str,
        kind: &str,
        installed: bool,
    ) -> Result<Value, String> {
        let key = match kind {
            "theme" => "installedThemes",
            "extension" => "installedExtensions",
            _ => return Err(format!("Unsupported marketplace package kind: {kind}")),
        };
        self.update(|data| {
            let installed_ids = array_mut(data, key);
            if installed && !installed_ids.iter().any(|item| item.as_str() == Some(id)) {
                installed_ids.push(Value::String(id.to_string()));
            } else if !installed {
                installed_ids.retain(|item| item.as_str() != Some(id));
            }
            Ok(json!({
                "themes": data["installedThemes"],
                "extensions": data["installedExtensions"]
            }))
        })
    }

    fn update<F>(&self, action: F) -> Result<Value, String>
    where
        F: FnOnce(&mut Value) -> Result<Value, String>,
    {
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Library data lock was poisoned".to_string())?;
        let previous = data.clone();
        let result = action(&mut data)?;
        if let Err(error) = persist(&self.path, &data) {
            *data = previous;
            return Err(error);
        }
        Ok(result)
    }
}

fn normalize(mut data: Value) -> Value {
    let defaults = default_data();
    let object = data.as_object_mut();
    let Some(object) = object else {
        return defaults;
    };
    for key in [
        "favorites",
        "playlists",
        "history",
        "installedThemes",
        "installedExtensions",
        "podcastSubscriptions",
    ] {
        if !object.get(key).map(Value::is_array).unwrap_or(false) {
            object.insert(key.into(), defaults[key].clone());
        }
    }
    if !object
        .get("playStats")
        .map(Value::is_object)
        .unwrap_or(false)
    {
        object.insert("playStats".into(), defaults["playStats"].clone());
    }
    if !object
        .get("localDirectories")
        .map(Value::is_array)
        .unwrap_or(false)
    {
        object.insert(
            "localDirectories".into(),
            defaults["localDirectories"].clone(),
        );
    }
    if !object
        .get("totalListeningSeconds")
        .map(Value::is_number)
        .unwrap_or(false)
    {
        object.insert(
            "totalListeningSeconds".into(),
            defaults["totalListeningSeconds"].clone(),
        );
    }
    let preferences = object
        .entry("preferences")
        .or_insert_with(|| defaults["preferences"].clone());
    if !preferences.is_object() {
        *preferences = defaults["preferences"].clone();
    } else if let (Some(existing), Some(defaults)) = (
        preferences.as_object_mut(),
        defaults["preferences"].as_object(),
    ) {
        for (key, value) in defaults {
            existing.entry(key.clone()).or_insert_with(|| value.clone());
        }
    }
    data
}

fn default_data() -> Value {
    json!({
        "favorites": [],
        "playlists": [],
        "playStats": {},
        "totalListeningSeconds": 0,
        "localDirectories": [],
        "history": [],
        "installedThemes": [],
        "installedExtensions": [],
        "podcastSubscriptions": [],
        "preferences": {
            "theme": "dark",
            "seedColor": "#cbb9f5",
            "canvasEnabled": true,
            "normalization": false,
            "crossfade": 0,
            "lyricsOffset": 0,
            "lyricsFontSize": "medium",
            "lyricsControlsMode": "auto",
            "sponsorBlockEnabled": true,
            "discordRpcEnabled": true,
            "eqBands": [0, 0, 0, 0, 0],
            "eqPreset": "Flat",
            "volume": 1.0
        }
    })
}

fn persist(path: &Path, data: &Value) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "Library data path has no parent directory".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create library directory: {error}"))?;
    let temporary_path = path.with_extension("json.tmp");
    let contents = serde_json::to_vec_pretty(data)
        .map_err(|error| format!("Could not serialize library data: {error}"))?;
    fs::write(&temporary_path, contents)
        .map_err(|error| format!("Could not write library data: {error}"))?;
    fs::rename(&temporary_path, path)
        .map_err(|error| format!("Could not replace library data: {error}"))
}

fn array_mut<'a>(data: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
    data[key]
        .as_array_mut()
        .expect("normalized library arrays are always arrays")
}

fn string_field<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value[key]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("Track is missing a valid `{key}`"))
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::Store;
    use serde_json::json;

    #[test]
    fn favorites_and_playlists_survive_reopening_the_store() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("library-data.json");
        let store = Store::open(path.clone()).unwrap();

        store
            .toggle_favorite(&json!({"id": "track-1", "title": "First"}))
            .unwrap();
        store.create_playlist(&json!("Road trip")).unwrap();

        let reopened = Store::open(path).unwrap();
        let data = reopened.get_state().unwrap();
        assert_eq!(data["favorites"][0]["id"], "track-1");
        assert_eq!(data["playlists"][0]["name"], "Road trip");
    }

    #[test]
    fn toggling_a_favorite_removes_an_existing_track() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::open(directory.path().join("library-data.json")).unwrap();
        let track = json!({"id": "track-1", "title": "First"});

        store.toggle_favorite(&track).unwrap();
        let favorites = store.toggle_favorite(&track).unwrap();

        assert_eq!(favorites, json!([]));
    }

    #[test]
    fn native_extensions_are_persisted_without_duplicates() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("library-data.json");
        let store = Store::open(path.clone()).unwrap();

        store
            .set_addon_installed("compact-sidebar", "extension", true)
            .unwrap();
        store
            .set_addon_installed("compact-sidebar", "extension", true)
            .unwrap();
        let reopened = Store::open(path).unwrap();

        assert_eq!(
            reopened.get_installed_addons().unwrap()["extensions"],
            json!(["compact-sidebar"])
        );
    }

    #[test]
    fn podcast_subscriptions_are_persisted_idempotently_and_removed_by_feed_url() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("library-data.json");
        let store = Store::open(path.clone()).unwrap();
        let show = json!({"id": "show-1", "title": "Show", "feedUrl": "https://example.test/rss"});

        store.update_podcast_subscription(&show, true).unwrap();
        store.update_podcast_subscription(&show, true).unwrap();
        assert_eq!(store.get_podcast_subscriptions().unwrap(), json!([show]));

        let reopened = Store::open(path).unwrap();
        let subscriptions = reopened
            .update_podcast_subscription(&json!("https://example.test/rss"), false)
            .unwrap();
        assert_eq!(subscriptions, json!([]));
    }
}
