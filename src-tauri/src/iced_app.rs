use crate::{library, lyrics, marketplace, podcasts, storage::Store};
use iced::{
    application,
    widget::{button, column, container, row, scrollable, slider, text, text_input},
    Element, Length, Subscription, Task, Theme,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashSet, fs::File, path::PathBuf, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    Search,
    Lyrics,
    Spotify,
    Library,
    Podcasts,
    Marketplace,
    Settings,
}

impl Page {
    const ALL: [Self; 8] = [
        Self::Home,
        Self::Search,
        Self::Lyrics,
        Self::Spotify,
        Self::Library,
        Self::Podcasts,
        Self::Marketplace,
        Self::Settings,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Search => "Search",
            Self::Lyrics => "Lyrics",
            Self::Spotify => "Spotify",
            Self::Library => "Library",
            Self::Podcasts => "Podcasts",
            Self::Marketplace => "Marketplace",
            Self::Settings => "Settings",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Home => "Your music, in one place.",
            Self::Search => "Search tracks in your local library.",
            Self::Lyrics => "Synced lyrics for the track you are playing.",
            Self::Spotify => "Spotify account and playlist integration.",
            Self::Library => "Local music, favorites, and playlists.",
            Self::Podcasts => "Discover shows and browse RSS feeds.",
            Self::Marketplace => "TuneRust themes and interface extensions.",
            Self::Settings => "Appearance and application information.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LibraryTab {
    Local,
    Favorites,
    Playlists,
}

impl LibraryTab {
    const ALL: [Self; 3] = [Self::Local, Self::Favorites, Self::Playlists];

    fn label(self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::Favorites => "Favorites",
            Self::Playlists => "Playlists",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Track {
    id: String,
    title: String,
    artist: String,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    thumbnail: Option<String>,
    #[serde(default)]
    duration: f64,
    #[serde(default = "local_source")]
    source: String,
    #[serde(default)]
    path: Option<String>,
}

fn local_source() -> String {
    "local".to_string()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Playlist {
    id: String,
    name: String,
    #[serde(default)]
    tracks: Vec<Track>,
}

#[derive(Clone, Debug)]
struct ScanOutcome {
    tracks: Vec<Track>,
    errors: Vec<String>,
}

#[derive(Debug, Clone)]
enum Message {
    Navigate(Page),
    SearchChanged(String),
    PodcastSearchChanged(String),
    PodcastSearch,
    PodcastSearchComplete(Result<Value, String>),
    OpenPodcastFeed(String),
    PodcastFeedComplete(Result<Value, String>),
    SubscribePodcast(Value),
    UnsubscribePodcast(String),
    ChooseMusicFolder,
    LibraryScanComplete(ScanOutcome),
    ToggleFavorite(Track),
    LibraryTabSelected(LibraryTab),
    PlaylistNameChanged(String),
    CreatePlaylist,
    ApplyTheme(String),
    ToggleAddon(String, String),
    PlayTrack(Track),
    LyricsLoaded(String, Result<Value, String>),
    TogglePlayback,
    SeekChanged(f32),
    VolumeChanged(f32),
    PlaybackTick,
    ClearStatus,
}

#[derive(Default)]
struct AudioEngine {
    output: Option<rodio::MixerDeviceSink>,
    player: Option<rodio::Player>,
}

impl AudioEngine {
    fn play(&mut self, track: &Track) -> Result<(), String> {
        let path = track
            .path
            .as_deref()
            .ok_or_else(|| "Only local audio playback is implemented so far.".to_string())?;
        let file = File::open(path)
            .map_err(|error| format!("Could not open audio file {path}: {error}"))?;
        let decoder = rodio::Decoder::try_from(file)
            .map_err(|error| format!("Could not decode audio file {path}: {error}"))?;
        if self.output.is_none() {
            let mut output = rodio::DeviceSinkBuilder::open_default_sink()
                .map_err(|error| format!("Could not open an audio output device: {error}"))?;
            output.log_on_drop(false);
            self.output = Some(output);
        }
        if let Some(player) = &self.player {
            player.stop();
        }
        let output = self
            .output
            .as_ref()
            .ok_or_else(|| "Audio output device was not initialized".to_string())?;
        let player = rodio::Player::connect_new(output.mixer());
        player.append(decoder);
        player.play();
        self.player = Some(player);
        Ok(())
    }

    fn toggle(&self) -> Result<bool, String> {
        let player = self
            .player
            .as_ref()
            .ok_or_else(|| "Choose a local track before starting playback.".to_string())?;
        if player.is_paused() {
            player.play();
            Ok(true)
        } else {
            player.pause();
            Ok(false)
        }
    }

    fn seek(&self, seconds: f32) -> Result<(), String> {
        let player = self
            .player
            .as_ref()
            .ok_or_else(|| "No track is loaded.".to_string())?;
        player
            .try_seek(Duration::from_secs_f32(seconds.max(0.0)))
            .map_err(|error| format!("Could not seek in the current audio file: {error}"))
    }

    fn set_volume(&self, volume: f32) {
        if let Some(player) = &self.player {
            player.set_volume(volume.clamp(0.0, 1.0));
        }
    }

    fn position(&self) -> f32 {
        self.player
            .as_ref()
            .map(|player| player.get_pos().as_secs_f32())
            .unwrap_or_default()
    }

    fn is_playing(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|player| !player.is_paused() && !player.empty())
    }
}

struct App {
    store: Option<Store>,
    page: Page,
    library_tab: LibraryTab,
    tracks: Vec<Track>,
    directories: Vec<String>,
    favorites: Vec<Track>,
    playlists: Vec<Playlist>,
    podcast_subscriptions: Vec<Value>,
    podcast_results: Vec<Value>,
    podcast_feed: Option<Value>,
    installed_addons: Value,
    search_query: String,
    podcast_query: String,
    playlist_name: String,
    theme_mode: String,
    audio: AudioEngine,
    current_track: Option<Track>,
    lyrics: Option<Value>,
    lyrics_loading: bool,
    playback_position: f32,
    volume: f32,
    is_playing: bool,
    scanning: bool,
    loading_podcasts: bool,
    status: Option<String>,
}

impl App {
    fn subscription(&self) -> Subscription<Message> {
        if self.current_track.is_some() {
            iced::time::every(Duration::from_millis(250)).map(|_| Message::PlaybackTick)
        } else {
            Subscription::none()
        }
    }

    fn new() -> (Self, Task<Message>) {
        let mut app = Self {
            store: None,
            page: Page::Home,
            library_tab: LibraryTab::Local,
            tracks: Vec::new(),
            directories: Vec::new(),
            favorites: Vec::new(),
            playlists: Vec::new(),
            podcast_subscriptions: Vec::new(),
            podcast_results: Vec::new(),
            podcast_feed: None,
            installed_addons: json!({"themes": [], "extensions": []}),
            search_query: String::new(),
            podcast_query: String::new(),
            playlist_name: String::new(),
            theme_mode: "dark".to_string(),
            audio: AudioEngine::default(),
            current_track: None,
            lyrics: None,
            lyrics_loading: false,
            playback_position: 0.0,
            volume: 0.8,
            is_playing: false,
            scanning: false,
            loading_podcasts: false,
            status: None,
        };

        match Store::open(data_file()) {
            Ok(store) => {
                match store.get_state() {
                    Ok(state) => {
                        app.directories = string_array(&state["localDirectories"]);
                        app.favorites = decode_array(state["favorites"].clone(), "favorites")
                            .unwrap_or_else(|error| {
                                app.status = Some(error);
                                Vec::new()
                            });
                        app.playlists = decode_array(state["playlists"].clone(), "playlists")
                            .unwrap_or_else(|error| {
                                app.status = Some(error);
                                Vec::new()
                            });
                        app.podcast_subscriptions = state["podcastSubscriptions"]
                            .as_array()
                            .cloned()
                            .unwrap_or_default();
                        app.theme_mode = state["preferences"]["theme"]
                            .as_str()
                            .unwrap_or("dark")
                            .to_string();
                        app.volume = state["preferences"]["volume"]
                            .as_f64()
                            .unwrap_or(0.8)
                            .clamp(0.0, 1.0) as f32;
                        app.installed_addons = json!({
                            "themes": state["installedThemes"].as_array().cloned().unwrap_or_default(),
                            "extensions": state["installedExtensions"].as_array().cloned().unwrap_or_default()
                        });
                    }
                    Err(error) => app.status = Some(error),
                }
                app.store = Some(store);
            }
            Err(error) => app.status = Some(error),
        }

        if app.directories.is_empty() {
            (app, Task::none())
        } else {
            app.scanning = true;
            let directories = app.directories.clone();
            (
                app,
                Task::perform(
                    async move { scan_directories(directories) },
                    Message::LibraryScanComplete,
                ),
            )
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(page) => {
                self.page = page;
                self.status = None;
            }
            Message::SearchChanged(query) => self.search_query = query,
            Message::PodcastSearchChanged(query) => self.podcast_query = query,
            Message::PodcastSearch => {
                let query = self.podcast_query.trim().to_string();
                if query.is_empty() {
                    self.status = Some("Enter a podcast name to search.".to_string());
                    return Task::none();
                }
                self.loading_podcasts = true;
                return Task::perform(
                    async move { podcasts::search(&Value::String(query)).await },
                    Message::PodcastSearchComplete,
                );
            }
            Message::PodcastSearchComplete(result) => {
                self.loading_podcasts = false;
                match result {
                    Ok(results) => {
                        self.podcast_results = results.as_array().cloned().unwrap_or_default();
                        self.podcast_feed = None;
                        self.status = None;
                    }
                    Err(error) => self.status = Some(error),
                }
            }
            Message::OpenPodcastFeed(feed_url) => {
                self.loading_podcasts = true;
                return Task::perform(
                    async move { podcasts::get_feed(&Value::String(feed_url)).await },
                    Message::PodcastFeedComplete,
                );
            }
            Message::PodcastFeedComplete(result) => {
                self.loading_podcasts = false;
                match result {
                    Ok(feed) => {
                        self.podcast_feed = Some(feed);
                        self.status = None;
                    }
                    Err(error) => self.status = Some(error),
                }
            }
            Message::SubscribePodcast(show) => {
                if let Some(store) = &self.store {
                    match store.update_podcast_subscription(&show, true) {
                        Ok(subscriptions) => {
                            self.podcast_subscriptions =
                                subscriptions.as_array().cloned().unwrap_or_default();
                            self.status = Some("Podcast added to your subscriptions.".to_string());
                        }
                        Err(error) => self.status = Some(error),
                    }
                }
            }
            Message::UnsubscribePodcast(feed_url) => {
                if let Some(store) = &self.store {
                    match store.update_podcast_subscription(&json!(feed_url), false) {
                        Ok(subscriptions) => {
                            self.podcast_subscriptions =
                                subscriptions.as_array().cloned().unwrap_or_default();
                            self.status =
                                Some("Podcast removed from your subscriptions.".to_string());
                        }
                        Err(error) => self.status = Some(error),
                    }
                }
            }
            Message::ChooseMusicFolder => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose a music folder")
                    .pick_folder()
                {
                    let directory = path.to_string_lossy().into_owned();
                    if !self.directories.contains(&directory) {
                        self.directories.push(directory.clone());
                        self.persist_directories();
                    }
                    self.scanning = true;
                    return Task::perform(
                        async move { scan_directories(vec![directory]) },
                        Message::LibraryScanComplete,
                    );
                }
            }
            Message::LibraryScanComplete(outcome) => {
                self.scanning = false;
                let mut known = self
                    .tracks
                    .iter()
                    .map(|track| track.id.clone())
                    .collect::<HashSet<_>>();
                self.tracks.extend(
                    outcome
                        .tracks
                        .into_iter()
                        .filter(|track| known.insert(track.id.clone())),
                );
                self.tracks.sort_by(|left, right| {
                    left.title.to_lowercase().cmp(&right.title.to_lowercase())
                });
                self.status = if outcome.errors.is_empty() {
                    Some(format!(
                        "Library scan complete: {} tracks.",
                        self.tracks.len()
                    ))
                } else {
                    Some(format!(
                        "Some folders could not be scanned: {}",
                        outcome.errors.join("; ")
                    ))
                };
            }
            Message::ToggleFavorite(track) => {
                if let Some(store) = &self.store {
                    match serde_json::to_value(&track)
                        .map_err(|error| error.to_string())
                        .and_then(|value| store.toggle_favorite(&value))
                        .and_then(|value| decode_array(value, "favorites"))
                    {
                        Ok(favorites) => {
                            self.favorites = favorites;
                            self.status = Some("Favorites updated.".to_string());
                        }
                        Err(error) => self.status = Some(error),
                    }
                }
            }
            Message::LibraryTabSelected(tab) => self.library_tab = tab,
            Message::PlaylistNameChanged(name) => self.playlist_name = name,
            Message::CreatePlaylist => {
                let name = self.playlist_name.trim().to_string();
                if name.is_empty() {
                    self.status = Some("Enter a playlist name.".to_string());
                } else if let Some(store) = &self.store {
                    match store
                        .create_playlist(&json!(name))
                        .and_then(|value| decode_array(value, "playlists"))
                    {
                        Ok(playlists) => {
                            self.playlists = playlists;
                            self.playlist_name.clear();
                            self.status = Some(format!("Created playlist “{name}”."));
                        }
                        Err(error) => self.status = Some(error),
                    }
                }
            }
            Message::ApplyTheme(mode) => {
                self.theme_mode = mode.clone();
                if let Some(store) = &self.store {
                    if let Err(error) = store.save_preferences(&json!({"theme": mode})) {
                        self.status = Some(error);
                    }
                }
            }
            Message::ToggleAddon(id, kind) => {
                let installed = self.installed_addons[if kind == "theme" {
                    "themes"
                } else {
                    "extensions"
                }]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(&id)));
                if let Some(store) = &self.store {
                    match store.set_addon_installed(&id, &kind, !installed) {
                        Ok(addons) => self.installed_addons = addons,
                        Err(error) => self.status = Some(error),
                    }
                }
            }
            Message::PlayTrack(track) => match self.audio.play(&track) {
                Ok(()) => {
                    self.current_track = Some(track.clone());
                    self.lyrics = None;
                    self.lyrics_loading = true;
                    self.playback_position = 0.0;
                    self.is_playing = true;
                    if let Some(store) = &self.store {
                        if let Err(error) = serde_json::to_value(&track)
                            .map_err(|error| error.to_string())
                            .and_then(|value| store.record_play(&value))
                        {
                            self.status = Some(error);
                        } else {
                            self.status = None;
                        }
                    }
                    let track_id = track.id.clone();
                    return Task::perform(
                        async move {
                            let result = lyrics::get(&[
                                Value::String(track.title),
                                Value::String(track.artist),
                                json!(track.duration),
                            ])
                            .await;
                            (track_id, result)
                        },
                        |(track_id, result)| Message::LyricsLoaded(track_id, result),
                    );
                }
                Err(error) => self.status = Some(error),
            },
            Message::LyricsLoaded(track_id, result) => {
                if self.current_track.as_ref().map(|track| track.id.as_str())
                    == Some(track_id.as_str())
                {
                    self.lyrics_loading = false;
                    match result {
                        Ok(lyrics) => {
                            self.lyrics = Some(lyrics);
                            self.status = None;
                        }
                        Err(error) => self.status = Some(error),
                    }
                }
            }
            Message::TogglePlayback => match self.audio.toggle() {
                Ok(is_playing) => self.is_playing = is_playing,
                Err(error) => self.status = Some(error),
            },
            Message::SeekChanged(seconds) => match self.audio.seek(seconds) {
                Ok(()) => self.playback_position = seconds,
                Err(error) => self.status = Some(error),
            },
            Message::VolumeChanged(volume) => {
                self.volume = volume.clamp(0.0, 1.0);
                self.audio.set_volume(self.volume);
                if let Some(store) = &self.store {
                    if let Err(error) = store.save_preferences(&json!({"volume": self.volume})) {
                        self.status = Some(error);
                    }
                }
            }
            Message::PlaybackTick => {
                self.playback_position = self.audio.position();
                self.is_playing = self.audio.is_playing();
            }
            Message::ClearStatus => self.status = None,
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let navigation = Page::ALL.into_iter().fold(
            column![text("♫  TuneRust").size(24), text("MUSIC PLAYER").size(11)].spacing(18),
            |items, page| {
                let label = if self.page == page {
                    format!("●  {}", page.label())
                } else {
                    format!("   {}", page.label())
                };
                items.push(
                    button(text(label).size(15))
                        .width(Length::Fill)
                        .on_press(Message::Navigate(page)),
                )
            },
        );
        let sidebar = container(navigation)
            .width(Length::Fixed(215.0))
            .height(Length::Fill)
            .padding(20);

        let content = column![
            row![column![
                text(self.page.label()).size(28),
                text(self.page.description()).size(14),
            ]
            .spacing(4),],
            self.status_view(),
            scrollable(self.page_view()).height(Length::Fill),
            self.player_bar(),
        ]
        .spacing(18)
        .padding(24)
        .width(Length::Fill);

        container(row![sidebar, content].height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn status_view(&self) -> Element<'_, Message> {
        if let Some(status) = &self.status {
            row![
                text(status).size(13),
                button("Dismiss").on_press(Message::ClearStatus)
            ]
            .spacing(12)
            .into()
        } else {
            container(text("")).height(Length::Shrink).into()
        }
    }

    fn page_view(&self) -> Element<'_, Message> {
        match self.page {
            Page::Home => self.home_view(),
            Page::Search => self.search_view(),
            Page::Lyrics => self.lyrics_view(),
            Page::Spotify => self.spotify_view(),
            Page::Library => self.library_view(),
            Page::Podcasts => self.podcasts_view(),
            Page::Marketplace => self.marketplace_view(),
            Page::Settings => self.settings_view(),
        }
    }

    fn home_view(&self) -> Element<'_, Message> {
        let mut content = column![
            text("Welcome to TuneRust").size(25),
            text("A native Rust desktop music player.").size(15),
            row![
                button("Open Library").on_press(Message::Navigate(Page::Library)),
                button("Search local tracks").on_press(Message::Navigate(Page::Search)),
                button("Browse Marketplace").on_press(Message::Navigate(Page::Marketplace)),
            ]
            .spacing(10),
            text("Recently added").size(19),
        ]
        .spacing(18);

        if self.tracks.is_empty() {
            content = content.push(text(
                "Your library is empty. Add a music folder in the Library page to get started.",
            ));
        } else {
            for track in self.tracks.iter().take(6) {
                content = content.push(self.track_row(track));
            }
        }
        content.into()
    }

    fn search_view(&self) -> Element<'_, Message> {
        let query = self.search_query.trim().to_lowercase();
        let results = self
            .tracks
            .iter()
            .filter(|track| {
                query.is_empty()
                    || track.title.to_lowercase().contains(&query)
                    || track.artist.to_lowercase().contains(&query)
                    || track
                        .album
                        .as_deref()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&query)
            })
            .collect::<Vec<_>>();
        let mut content = column![
            text_input(
                "Search local tracks by title, artist, or album",
                &self.search_query
            )
            .on_input(Message::SearchChanged),
            text(format!("{} matching tracks", results.len())).size(13),
        ]
        .spacing(12);
        for track in results {
            content = content.push(self.track_row(track));
        }
        content.into()
    }

    fn spotify_view(&self) -> Element<'_, Message> {
        column![
            text("Spotify integration is not yet available in the Rust application.").size(16),
            text(
                "Account sign-in, playlist loading, and stream resolution still need to be ported."
            ),
        ]
        .spacing(10)
        .into()
    }

    fn lyrics_view(&self) -> Element<'_, Message> {
        let Some(track) = &self.current_track else {
            return text("Start playing a local track to look up its lyrics.").into();
        };
        let Some(lyrics) = &self.lyrics else {
            return text(if self.lyrics_loading {
                format!("Looking up lyrics for “{}”…", track.title)
            } else {
                "Lyrics are not available for this track.".to_string()
            })
            .into();
        };

        let synced = lyrics["synced"].as_array().cloned().unwrap_or_default();
        let mut content = column![
            text(&track.title).size(24),
            text(&track.artist).size(15),
            text(format!(
                "Lyrics · {}",
                lyrics["source"].as_str().unwrap_or("Unknown source")
            ))
            .size(12),
        ]
        .spacing(12);

        if synced.is_empty() {
            let plain = lyrics["plain"]
                .as_str()
                .filter(|text| !text.trim().is_empty())
                .unwrap_or("No lyrics found.");
            content = content.push(text(plain));
        } else {
            let active_line = current_lyric_index(&synced, self.playback_position);
            for (index, line) in synced.iter().enumerate() {
                let timestamp = line["time"].as_f64().unwrap_or_default();
                let lyric_text = line["text"].as_str().unwrap_or_default().to_string();
                content = content.push(
                    button(text(lyric_text).size(18))
                        .width(Length::Fill)
                        .on_press(Message::SeekChanged(timestamp as f32))
                        .style(if Some(index) == active_line {
                            button::primary
                        } else {
                            button::text
                        }),
                );
            }
        }
        content.into()
    }

    fn library_view(&self) -> Element<'_, Message> {
        let mut content = column![
            row![
                button("Add Music Folder").on_press(Message::ChooseMusicFolder),
                text(if self.scanning {
                    "Scanning folders…".to_string()
                } else {
                    format!("{} local tracks", self.tracks.len())
                }),
            ]
            .spacing(12),
            row(LibraryTab::ALL
                .into_iter()
                .map(|tab| {
                    let label = format!(
                        "{}{}",
                        tab.label(),
                        match tab {
                            LibraryTab::Local => format!(" ({})", self.tracks.len()),
                            LibraryTab::Favorites => format!(" ({})", self.favorites.len()),
                            LibraryTab::Playlists => format!(" ({})", self.playlists.len()),
                        }
                    );
                    button(text(label))
                        .on_press(Message::LibraryTabSelected(tab))
                        .into()
                })
                .collect::<Vec<Element<'_, Message>>>(),)
            .spacing(8),
        ]
        .spacing(14);

        match self.library_tab {
            LibraryTab::Local => {
                if self.tracks.is_empty() {
                    content = content.push(text(
                        "No local music yet. Add a folder to scan for audio files.",
                    ));
                } else {
                    for track in &self.tracks {
                        content = content.push(self.track_row(track));
                    }
                }
            }
            LibraryTab::Favorites => {
                if self.favorites.is_empty() {
                    content = content.push(text("Your favorite tracks will appear here."));
                } else {
                    for track in &self.favorites {
                        content = content.push(self.track_row(track));
                    }
                }
            }
            LibraryTab::Playlists => {
                content = content.push(
                    row![
                        text_input("New playlist name", &self.playlist_name)
                            .on_input(Message::PlaylistNameChanged),
                        button("Create").on_press(Message::CreatePlaylist),
                    ]
                    .spacing(8),
                );
                if self.playlists.is_empty() {
                    content = content.push(text("Create a playlist to organize your music."));
                } else {
                    for playlist in &self.playlists {
                        content = content.push(text(format!(
                            "{} — {} tracks",
                            playlist.name,
                            playlist.tracks.len()
                        )));
                    }
                }
            }
        }
        content.into()
    }

    fn podcasts_view(&self) -> Element<'_, Message> {
        let mut content = column![row![
            text_input(
                "Search Apple Podcasts or paste an RSS feed URL",
                &self.podcast_query
            )
            .on_input(Message::PodcastSearchChanged)
            .on_submit(Message::PodcastSearch),
            button(if self.loading_podcasts {
                "Loading…"
            } else {
                "Search"
            })
            .on_press(Message::PodcastSearch),
        ]
        .spacing(8),]
        .spacing(14);

        if let Some(feed) = &self.podcast_feed {
            let show = &feed["show"];
            content = content.push(text(show["title"].as_str().unwrap_or("Podcast")).size(22));
            content = content.push(text(show["author"].as_str().unwrap_or("Unknown creator")));
            if let Some(episodes) = feed["episodes"].as_array() {
                for episode in episodes {
                    content = content.push(text(format!(
                        "{} · {}",
                        episode["title"].as_str().unwrap_or("Untitled episode"),
                        episode["pubDate"].as_str().unwrap_or_default()
                    )));
                }
            }
        } else {
            for show in &self.podcast_results {
                let feed_url = show["feedUrl"].as_str().unwrap_or_default().to_string();
                let is_subscribed = self
                    .podcast_subscriptions
                    .iter()
                    .any(|item| item["feedUrl"].as_str() == Some(&feed_url));
                content = content.push(
                    row![
                        column![
                            text(show["title"].as_str().unwrap_or("Podcast")).size(16),
                            text(show["author"].as_str().unwrap_or("Unknown creator")).size(13),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        button("Open Feed").on_press(Message::OpenPodcastFeed(feed_url.clone())),
                        button(if is_subscribed {
                            "Subscribed"
                        } else {
                            "Subscribe"
                        })
                        .on_press(Message::SubscribePodcast(show.clone())),
                    ]
                    .spacing(8),
                );
            }
        }

        if !self.podcast_subscriptions.is_empty() {
            content = content.push(text("Subscriptions").size(18));
            for show in &self.podcast_subscriptions {
                let feed_url = show["feedUrl"].as_str().unwrap_or_default().to_string();
                content = content.push(
                    row![
                        text(show["title"].as_str().unwrap_or("Podcast").to_string())
                            .width(Length::Fill),
                        button("Remove").on_press(Message::UnsubscribePodcast(feed_url)),
                    ]
                    .spacing(8),
                );
            }
        }
        content.into()
    }

    fn marketplace_view(&self) -> Element<'_, Message> {
        let items = marketplace::catalog();
        let mut content = column![text(
            "Native TuneRust themes and extensions. Spicetify packages are not compatible."
        ),]
        .spacing(14);
        if let Some(items) = items.as_array() {
            for item in items {
                let id = item["id"].as_str().unwrap_or_default().to_string();
                let kind = item["kind"].as_str().unwrap_or_default().to_string();
                let installed = self.installed_addons[if kind == "theme" {
                    "themes"
                } else {
                    "extensions"
                }]
                .as_array()
                .is_some_and(|installed| installed.iter().any(|entry| entry.as_str() == Some(&id)));
                let action = if kind == "theme" {
                    "Apply Theme"
                } else if installed {
                    "Uninstall"
                } else {
                    "Install"
                };
                content = content.push(
                    row![
                        column![
                            text(item["name"].as_str().unwrap_or("Package").to_string()).size(17),
                            text(item["description"].as_str().unwrap_or_default().to_string())
                                .size(13),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        button(action).on_press(if kind == "theme" {
                            Message::ApplyTheme(id)
                        } else {
                            Message::ToggleAddon(id, kind)
                        }),
                    ]
                    .spacing(10),
                );
            }
        }
        content.into()
    }

    fn settings_view(&self) -> Element<'_, Message> {
        column![
            text("Appearance").size(20),
            row![
                button("Dark").on_press(Message::ApplyTheme("dark".to_string())),
                button("Light").on_press(Message::ApplyTheme("light".to_string())),
                button("AMOLED").on_press(Message::ApplyTheme("amoled".to_string())),
            ]
            .spacing(8),
            text(format!("Current theme: {}", self.theme_mode)),
            text("TuneRust is being migrated to a fully Rust-native desktop application."),
            text(
                "Playback, online music services, and several integrations are still being ported."
            ),
        ]
        .spacing(14)
        .into()
    }

    fn track_row<'a>(&self, track: &'a Track) -> Element<'a, Message> {
        let is_favorite = self
            .favorites
            .iter()
            .any(|favorite| favorite.id == track.id);
        row![
            column![
                text(track.title.clone()).size(15),
                text(format!(
                    "{} · {}",
                    track.artist,
                    track.album.as_deref().unwrap_or("Unknown album")
                ))
                .size(12),
            ]
            .spacing(4)
            .width(Length::Fill),
            button("Play").on_press(Message::PlayTrack(track.clone())),
            button(if is_favorite { "♥" } else { "♡" })
                .on_press(Message::ToggleFavorite(track.clone())),
        ]
        .spacing(10)
        .into()
    }

    fn player_bar(&self) -> Element<'_, Message> {
        if let Some(track) = &self.current_track {
            let duration = track.duration.max(1.0) as f32;
            container(
                column![
                    slider(
                        0.0..=duration,
                        self.playback_position.min(duration),
                        Message::SeekChanged
                    ),
                    row![
                        column![
                            text(track.title.clone()).size(14),
                            text(track.artist.clone()).size(11),
                        ]
                        .spacing(3)
                        .width(Length::Fill),
                        button(if self.is_playing { "Pause" } else { "Resume" })
                            .on_press(Message::TogglePlayback),
                        text(format!(
                            "{} / {}",
                            format_time(self.playback_position),
                            format_time(track.duration as f32)
                        ))
                        .size(12),
                        text("Volume").size(12),
                        slider(0.0..=1.0, self.volume, Message::VolumeChanged)
                            .width(Length::Fixed(110.0)),
                    ]
                    .spacing(12),
                ]
                .spacing(8),
            )
            .width(Length::Fill)
            .padding(12)
            .into()
        } else {
            container(
                row![
                    text("♫").size(18),
                    column![
                        text("No track playing").size(14),
                        text("Select a local track to play it.").size(11),
                    ]
                    .spacing(3),
                ]
                .spacing(12),
            )
            .width(Length::Fill)
            .padding(12)
            .into()
        }
    }

    fn persist_directories(&mut self) {
        if let Some(store) = &self.store {
            if let Err(error) = store.save_directories(&json!(self.directories)) {
                self.status = Some(error);
            }
        }
    }
}

fn format_time(seconds: f32) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn data_file() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
                })
        })
        .unwrap_or_else(std::env::temp_dir);
    base.join("com.hari45wavin.tunerust")
        .join("library-data.json")
}

fn decode_array<T: DeserializeOwned>(value: Value, label: &str) -> Result<Vec<T>, String> {
    serde_json::from_value(value)
        .map_err(|error| format!("Could not load {label} from library data: {error}"))
}

fn string_array(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn scan_directories(directories: Vec<String>) -> ScanOutcome {
    let mut tracks = Vec::new();
    let mut errors = Vec::new();
    for directory in directories {
        match library::scan(&json!(directory)) {
            Ok(scanned) => match scanned.as_array() {
                Some(items) => {
                    for item in items {
                        match track_from_metadata(item) {
                            Ok(track) => tracks.push(track),
                            Err(error) => errors.push(error),
                        }
                    }
                }
                None => errors.push(format!(
                    "Library scanner returned invalid data for {directory}"
                )),
            },
            Err(error) => errors.push(error),
        }
    }
    ScanOutcome { tracks, errors }
}

fn track_from_metadata(metadata: &Value) -> Result<Track, String> {
    let path = metadata["path"]
        .as_str()
        .ok_or_else(|| "Scanned track metadata is missing its path".to_string())?
        .to_string();
    Ok(Track {
        id: path.clone(),
        title: metadata["title"]
            .as_str()
            .unwrap_or("Unknown Track")
            .to_string(),
        artist: metadata["artist"]
            .as_str()
            .unwrap_or("Unknown Artist")
            .to_string(),
        album: metadata["album"].as_str().map(str::to_string),
        thumbnail: metadata["thumbnail"].as_str().map(str::to_string),
        duration: metadata["duration"].as_f64().unwrap_or_default(),
        source: "local".to_string(),
        path: Some(path),
    })
}

pub fn run() {
    let app = application("TuneRust", App::update, App::view)
        .theme(|state: &App| {
            if state.theme_mode == "light" {
                Theme::Light
            } else {
                Theme::Dark
            }
        })
        .subscription(App::subscription)
        .window_size(iced::Size::new(1200.0, 780.0));
    if let Err(error) = app.run_with(App::new) {
        eprintln!("TuneRust failed to start: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::{track_from_metadata, Page};
    use serde_json::json;

    #[test]
    fn scanned_audio_metadata_becomes_a_local_track() {
        let track = track_from_metadata(&json!({
            "path": "C:\\Music\\song.flac",
            "title": "Song",
            "artist": "Artist",
            "album": "Album",
            "duration": 120.5
        }))
        .unwrap();
        assert_eq!(track.id, "C:\\Music\\song.flac");
        assert_eq!(track.source, "local");
        assert_eq!(track.duration, 120.5);
    }

    #[test]
    fn navigation_has_all_primary_pages() {
        assert_eq!(Page::ALL.len(), 8);
        assert_eq!(Page::Library.label(), "Library");
    }

    #[test]
    fn synced_lyrics_highlight_the_latest_elapsed_line() {
        let lines = vec![
            json!({"time": 1.0, "text": "first"}),
            json!({"time": 4.5, "text": "second"}),
        ];

        assert_eq!(super::current_lyric_index(&lines, 4.4), Some(0));
        assert_eq!(super::current_lyric_index(&lines, 4.5), Some(1));
    }
}

fn current_lyric_index(lines: &[Value], position: f32) -> Option<usize> {
    lines
        .iter()
        .enumerate()
        .take_while(|(_, line)| line["time"].as_f64().unwrap_or_default() <= position as f64)
        .map(|(index, _)| index)
        .last()
}
