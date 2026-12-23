use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "ogg", "m4a", "aac", "opus", "wma", "ape", "mpc",
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackMetadata {
    path: String,
    title: String,
    artist: String,
    album: String,
    album_artist: String,
    track_number: u32,
    duration: f64,
    year: u32,
    format: String,
}

pub fn scan(directory: &serde_json::Value) -> Result<serde_json::Value, String> {
    let directory = directory
        .as_str()
        .ok_or_else(|| "Library directory must be a path".to_string())?;
    let root = Path::new(directory);
    if !root.exists() {
        return Ok(serde_json::json!([]));
    }
    if !root.is_dir() {
        return Err(format!("Library path is not a directory: {directory}"));
    }

    let mut files = Vec::new();
    collect_audio_files(root, &mut files)?;
    files.sort();
    let tracks = files
        .into_iter()
        .map(|path| metadata_for_path(&path))
        .collect::<Vec<_>>();
    serde_json::to_value(tracks).map_err(|error| error.to_string())
}

pub fn metadata(path: &serde_json::Value) -> Result<serde_json::Value, String> {
    let path = path
        .as_str()
        .ok_or_else(|| "Metadata path must be a string".to_string())?;
    serde_json::to_value(metadata_for_path(Path::new(path))).map_err(|error| error.to_string())
}

fn collect_audio_files(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(directory)
        .map_err(|error| format!("Could not read directory {}: {error}", directory.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("Could not read directory entry: {error}"))?;
        let file_type = entry
            .file_type()
            .map_err(|error| format!("Could not inspect {}: {error}", entry.path().display()))?;
        if file_type.is_dir() {
            collect_audio_files(&entry.path(), files)?;
        } else if file_type.is_file() && is_audio_file(&entry.path()) {
            files.push(entry.path());
        }
    }
    Ok(())
}

fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            AUDIO_EXTENSIONS
                .iter()
                .any(|supported| extension.eq_ignore_ascii_case(supported))
        })
        .unwrap_or(false)
}

fn metadata_for_path(path: &Path) -> TrackMetadata {
    let title = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("Unknown Track")
        .to_string();
    let format = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_uppercase();
    TrackMetadata {
        path: path.to_string_lossy().into_owned(),
        title,
        artist: "Unknown Artist".into(),
        album: "Unknown Album".into(),
        album_artist: "Unknown Artist".into(),
        track_number: 0,
        duration: 0.0,
        year: 0,
        format,
    }
}

#[cfg(test)]
mod tests {
    use super::scan;
    use serde_json::json;
    use std::fs;

    #[test]
    fn recursive_scan_includes_supported_audio_only() {
        let directory = tempfile::tempdir().unwrap();
        let nested = directory.path().join("album");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("01 - Song.FLAC"), []).unwrap();
        fs::write(nested.join("cover.jpg"), []).unwrap();
        fs::write(directory.path().join("voice.ogg"), []).unwrap();

        let tracks = scan(&json!(directory.path().to_string_lossy())).unwrap();

        assert_eq!(tracks.as_array().unwrap().len(), 2);
        assert!(tracks[0]["path"].as_str().unwrap().ends_with("Song.FLAC"));
        assert_eq!(tracks[0]["format"], "FLAC");
    }
}
