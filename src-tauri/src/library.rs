use lofty::{
    file::{AudioFile, TaggedFileExt},
    tag::ItemKey,
};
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
    let filename_title = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("Unknown Track")
        .to_string();
    let format = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_uppercase();
    let tagged_file = lofty::read_from_path(path).ok();
    let tag = tagged_file
        .as_ref()
        .and_then(|file| file.primary_tag().or_else(|| file.first_tag()));
    let artist = tag
        .and_then(|tag| tag.get_string(ItemKey::TrackArtist))
        .or_else(|| tag.and_then(|tag| tag.get_string(ItemKey::AlbumArtist)))
        .unwrap_or("Unknown Artist")
        .to_string();
    let album_artist = tag
        .and_then(|tag| tag.get_string(ItemKey::AlbumArtist))
        .unwrap_or(&artist)
        .to_string();
    let year = tag
        .and_then(|tag| {
            tag.get_string(ItemKey::RecordingDate)
                .or_else(|| tag.get_string(ItemKey::Year))
        })
        .and_then(|date| {
            date.split(|character: char| !character.is_ascii_digit())
                .find(|part| part.len() >= 4)
                .and_then(|part| part[..4].parse().ok())
        })
        .unwrap_or_default();
    let track_number = tag
        .and_then(|tag| tag.get_string(ItemKey::TrackNumber))
        .and_then(|track| track.split('/').next())
        .and_then(|track| track.trim().parse().ok())
        .unwrap_or_default();

    TrackMetadata {
        path: path.to_string_lossy().into_owned(),
        title: tag
            .and_then(|tag| tag.get_string(ItemKey::TrackTitle))
            .unwrap_or(&filename_title)
            .to_string(),
        artist,
        album: tag
            .and_then(|tag| tag.get_string(ItemKey::AlbumTitle))
            .unwrap_or("Unknown Album")
            .to_string(),
        album_artist,
        track_number,
        duration: tagged_file
            .as_ref()
            .map(|file| file.properties().duration().as_secs_f64())
            .unwrap_or_default(),
        year,
        format,
    }
}

#[cfg(test)]
mod tests {
    use super::{metadata_for_path, scan};
    use serde_json::json;
    use std::{fs, path::Path};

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

    #[test]
    fn unreadable_audio_metadata_falls_back_to_filename() {
        let metadata = metadata_for_path(Path::new("C:\\Music\\01 - Song.mp3"));

        assert_eq!(metadata.title, "01 - Song");
        assert_eq!(metadata.artist, "Unknown Artist");
        assert_eq!(metadata.album, "Unknown Album");
        assert_eq!(metadata.duration, 0.0);
    }
}
