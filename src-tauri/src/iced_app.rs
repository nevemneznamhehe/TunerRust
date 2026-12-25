use crate::{
    discord, lastfm, library, lyrics, marketplace, podcasts, sponsorblock, storage::Store, updates,
    ytmusic,
};
use iced::{
    application, border, theme,
    widget::{
        button, column, container, horizontal_rule, horizontal_space, image, row, scrollable,
        slider, text, text_input, vertical_rule,
    },
    Alignment, Background, Border, Color, Element, Length, Shadow, Subscription, Task, Theme,
    Vector,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const FALLBACK_CATEGORIES: [(&str, &str); 6] = [
    ("trending", "Trending"),
    ("global_top", "Global Top"),
    ("pop", "Pop"),
    ("hiphop", "Hip-Hop"),
    ("lofi", "Chill & Lo-Fi"),
    ("romantic", "Romance"),
];

const EQ_BAR_HEIGHTS: [f32; 12] = [7.0, 13.0, 9.0, 18.0, 11.0, 6.0, 15.0, 9.0, 19.0, 12.0, 7.0, 14.0];

// ============================================================================
// TuneRust Signal Design System (exact parity with src/renderer/styles/globals.css)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ThemeMode {
    Dark,
    Amoled,
    Light,
}

impl ThemeMode {
    fn from_str(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "amoled" => Self::Amoled,
            _ => Self::Dark,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Amoled => "amoled",
            Self::Light => "light",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Dark => "Signal Dark",
            Self::Amoled => "AMOLED Black",
            Self::Light => "Clean Light",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct SignalPalette {
    surface: Color,
    surface_container: Color,
    surface_container_high: Color,
    surface_container_highest: Color,
    outline: Color,
    outline_variant: Color,
    on_surface: Color,
    on_surface_variant: Color,
    primary: Color,
    on_primary: Color,
    primary_container: Color,
    on_primary_container: Color,
    secondary: Color,
    tertiary: Color,
    error: Color,
    error_container: Color,
    on_error_container: Color,
    hero_bg: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

fn with_alpha(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

impl SignalPalette {
    fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                surface: rgb(0x08, 0x0c, 0x12),
                surface_container: rgb(0x0c, 0x12, 0x1b),
                surface_container_high: rgb(0x12, 0x1b, 0x27),
                surface_container_highest: rgb(0x1a, 0x27, 0x34),
                outline: rgb(0x63, 0x79, 0x85),
                outline_variant: rgb(0x29, 0x39, 0x45),
                on_surface: rgb(0xe6, 0xf0, 0xf2),
                on_surface_variant: rgb(0x9a, 0xad, 0xb6),
                primary: rgb(0x75, 0xf3, 0xd0),
                on_primary: rgb(0x06, 0x23, 0x1d),
                primary_container: rgb(0x10, 0x42, 0x37),
                on_primary_container: rgb(0xb6, 0xff, 0xe9),
                secondary: rgb(0xc4, 0xf4, 0x6f),
                tertiary: rgb(0xc5, 0xa5, 0xff),
                error: rgb(0xff, 0x82, 0x96),
                error_container: rgba(0x52, 0x14, 0x22, 0.85),
                on_error_container: rgb(0xff, 0xc7, 0xd0),
                hero_bg: rgb(0x0d, 0x18, 0x21),
            },
            ThemeMode::Amoled => Self {
                surface: rgb(0x00, 0x00, 0x00),
                surface_container: rgb(0x05, 0x07, 0x0a),
                surface_container_high: rgb(0x0e, 0x13, 0x1a),
                surface_container_highest: rgb(0x16, 0x1e, 0x29),
                outline: rgb(0x63, 0x79, 0x85),
                outline_variant: rgb(0x1f, 0x2a, 0x33),
                on_surface: rgb(0xee, 0xf6, 0xf7),
                on_surface_variant: rgb(0x96, 0xa9, 0xb2),
                primary: rgb(0x75, 0xf3, 0xd0),
                on_primary: rgb(0x06, 0x23, 0x1d),
                primary_container: rgb(0x0e, 0x38, 0x2e),
                on_primary_container: rgb(0xb6, 0xff, 0xe9),
                secondary: rgb(0xc4, 0xf4, 0x6f),
                tertiary: rgb(0xc5, 0xa5, 0xff),
                error: rgb(0xff, 0x82, 0x96),
                error_container: rgba(0x47, 0x10, 0x1d, 0.9),
                on_error_container: rgb(0xff, 0xc7, 0xd0),
                hero_bg: rgb(0x08, 0x10, 0x17),
            },
            ThemeMode::Light => Self {
                surface: rgb(0xf4, 0xf7, 0xf9),
                surface_container: rgb(0xff, 0xff, 0xff),
                surface_container_high: rgb(0xe9, 0xef, 0xf3),
                surface_container_highest: rgb(0xdb, 0xe4, 0xea),
                outline: rgb(0x6f, 0x84, 0x91),
                outline_variant: rgb(0xc8, 0xd4, 0xdc),
                on_surface: rgb(0x10, 0x19, 0x20),
                on_surface_variant: rgb(0x4f, 0x63, 0x70),
                primary: rgb(0x0b, 0x7a, 0x62),
                on_primary: rgb(0xff, 0xff, 0xff),
                primary_container: rgb(0xc9, 0xf7, 0xea),
                on_primary_container: rgb(0x06, 0x2e, 0x25),
                secondary: rgb(0x47, 0x6c, 0x0c),
                tertiary: rgb(0x5b, 0x35, 0xa3),
                error: rgb(0xba, 0x1a, 0x3c),
                error_container: rgb(0xff, 0xe0, 0xe5),
                on_error_container: rgb(0x4f, 0x06, 0x15),
                hero_bg: rgb(0xe8, 0xf4, 0xf1),
            },
        }
    }

    fn iced_theme(self, mode: ThemeMode) -> Theme {
        let name = match mode {
            ThemeMode::Dark => "TuneRust Signal Dark",
            ThemeMode::Amoled => "TuneRust AMOLED",
            ThemeMode::Light => "TuneRust Clean Light",
        };
        Theme::custom(
            name.to_string(),
            theme::Palette {
                background: self.surface,
                text: self.on_surface,
                primary: self.primary,
                success: self.secondary,
                danger: self.error,
            },
        )
    }
}

fn card_style(p: SignalPalette, radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(p.surface_container)),
        text_color: Some(p.on_surface),
        border: Border {
            color: with_alpha(p.outline_variant, 0.7),
            width: 1.0,
            radius: border::Radius::from(radius),
        },
        shadow: Shadow::default(),
    }
}

fn hero_style(p: SignalPalette) -> container::Style {
    container::Style {
        background: Some(Background::Color(p.hero_bg)),
        text_color: Some(p.on_surface),
        border: Border {
            color: with_alpha(p.primary, 0.28),
            width: 1.0,
            radius: border::Radius::from(18.0),
        },
        shadow: Shadow {
            color: with_alpha(p.primary, 0.08),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 28.0,
        },
    }
}

fn stat_card_style(p: SignalPalette) -> container::Style {
    container::Style {
        background: Some(Background::Color(p.surface_container_high)),
        text_color: Some(p.on_surface),
        border: Border {
            color: with_alpha(p.outline_variant, 0.55),
            width: 1.0,
            radius: border::Radius::from(12.0),
        },
        shadow: Shadow::default(),
    }
}

fn sidebar_style(p: SignalPalette) -> container::Style {
    container::Style {
        background: Some(Background::Color(p.surface_container)),
        text_color: Some(p.on_surface),
        border: Border {
            color: with_alpha(p.outline_variant, 0.6),
            width: 0.0,
            radius: border::Radius::from(0.0),
        },
        shadow: Shadow::default(),
    }
}

fn player_bar_style(p: SignalPalette) -> container::Style {
    container::Style {
        background: Some(Background::Color(p.surface_container)),
        text_color: Some(p.on_surface),
        border: Border {
            color: with_alpha(p.outline_variant, 0.7),
            width: 0.0,
            radius: border::Radius::from(0.0),
        },
        shadow: Shadow {
            color: rgba(0, 0, 0, 0.28),
            offset: Vector::new(0.0, -4.0),
            blur_radius: 16.0,
        },
    }
}

fn primary_button_style(p: SignalPalette, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Hovered => with_alpha(p.primary, 0.88),
            button::Status::Pressed => with_alpha(p.primary, 0.76),
            button::Status::Disabled => p.surface_container_highest,
            button::Status::Active => p.primary,
        };
        let fg = if matches!(status, button::Status::Disabled) {
            p.on_surface_variant
        } else {
            p.on_primary
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(radius),
            },
            shadow: Shadow::default(),
        }
    }
}

fn secondary_button_style(p: SignalPalette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border_color, fg) = if active {
            (
                with_alpha(p.primary, 0.14),
                with_alpha(p.primary, 0.45),
                p.primary,
            )
        } else {
            match status {
                button::Status::Hovered => (
                    p.surface_container_highest,
                    with_alpha(p.outline, 0.5),
                    p.on_surface,
                ),
                button::Status::Pressed => (
                    p.surface_container_high,
                    with_alpha(p.primary, 0.35),
                    p.on_surface,
                ),
                button::Status::Disabled => (
                    p.surface_container,
                    with_alpha(p.outline_variant, 0.4),
                    with_alpha(p.on_surface_variant, 0.5),
                ),
                button::Status::Active => (
                    p.surface_container_high,
                    with_alpha(p.outline_variant, 0.75),
                    p.on_surface,
                ),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: border::Radius::from(10.0),
            },
            shadow: Shadow::default(),
        }
    }
}

fn ghost_button_style(p: SignalPalette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if active {
            Some(Background::Color(with_alpha(p.primary, 0.12)))
        } else {
            match status {
                button::Status::Hovered => Some(Background::Color(p.surface_container_high)),
                button::Status::Pressed => Some(Background::Color(p.surface_container_highest)),
                _ => None,
            }
        };
        let border_color = if active {
            with_alpha(p.primary, 0.3)
        } else {
            Color::TRANSPARENT
        };
        let fg = if active {
            p.primary
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            p.on_surface
        } else {
            p.on_surface_variant
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: border::Radius::from(10.0),
            },
            shadow: Shadow::default(),
        }
    }
}

fn danger_button_style(p: SignalPalette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Hovered => with_alpha(p.error, 0.22),
            button::Status::Pressed => with_alpha(p.error, 0.32),
            _ => with_alpha(p.error, 0.1),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.error,
            border: Border {
                color: with_alpha(p.error, 0.35),
                width: 1.0,
                radius: border::Radius::from(8.0),
            },
            shadow: Shadow::default(),
        }
    }
}

fn input_style(p: SignalPalette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_theme, status| {
        let border_color = match status {
            text_input::Status::Focused => p.primary,
            text_input::Status::Hovered => p.outline,
            _ => with_alpha(p.outline_variant, 0.85),
        };
        text_input::Style {
            background: Background::Color(p.surface_container_high),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: border::Radius::from(10.0),
            },
            icon: p.on_surface_variant,
            placeholder: with_alpha(p.on_surface_variant, 0.7),
            value: p.on_surface,
            selection: with_alpha(p.primary, 0.32),
        }
    }
}

fn slider_style(p: SignalPalette, thin: bool) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_theme, status| {
        let active_color = match status {
            slider::Status::Hovered | slider::Status::Dragged => p.primary,
            slider::Status::Active => p.primary,
        };
        let radius = if thin {
            if matches!(status, slider::Status::Hovered | slider::Status::Dragged) {
                6.0
            } else {
                0.0
            }
        } else {
            6.0
        };
        slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(active_color),
                    Background::Color(p.surface_container_highest),
                ),
                width: if thin { 4.0 } else { 4.0 },
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::Radius::from(999.0),
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius },
                background: Background::Color(p.primary),
                border_width: if radius > 0.0 { 2.0 } else { 0.0 },
                border_color: p.surface_container,
            },
        }
    }
}

fn scrollable_style(p: SignalPalette) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |_theme, status| {
        let scroller_color = match status {
            scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => p.outline,
            scrollable::Status::Active => with_alpha(p.outline_variant, 0.8),
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                color: scroller_color,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::Radius::from(999.0),
                },
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
        }
    }
}

// ============================================================================
// Navigation, Domain Types, and Messages
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    Search,
    Spotify,
    Recap,
    Library,
    Podcasts,
    Marketplace,
    Settings,
}

impl Page {
    const ALL: [Self; 8] = [
        Self::Home,
        Self::Search,
        Self::Spotify,
        Self::Recap,
        Self::Library,
        Self::Podcasts,
        Self::Marketplace,
        Self::Settings,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Search => "Search",
            Self::Spotify => "Spotify",
            Self::Recap => "Recap",
            Self::Library => "Library",
            Self::Podcasts => "Podcasts",
            Self::Marketplace => "Marketplace",
            Self::Settings => "Settings",
        }
    }

    fn kicker(self) -> &'static str {
        match self {
            Self::Home => "Signal feed / personal audio",
            Self::Search => "Catalog / YouTube Music & local",
            Self::Spotify => "Bridge / Spotify library",
            Self::Recap => "Personal analytics / listening history",
            Self::Library => "Collection / folders & playlists",
            Self::Podcasts => "Feeds / Apple Podcasts & RSS",
            Self::Marketplace => "Add-ons / native TuneRust packages",
            Self::Settings => "System / appearance & integrations",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Home => "Curated feeds, live categories, and your local library.",
            Self::Search => "Search tracks, albums, artists, playlists, or local files.",
            Self::Spotify => "Inspect your saved Spotify bridge connection status.",
            Self::Recap => "A private look at what you have been listening to.",
            Self::Library => "Manage local music folders, favorites, and custom playlists.",
            Self::Podcasts => "Discover shows and inspect RSS episode feeds.",
            Self::Marketplace => "Native TuneRust themes and extensions.",
            Self::Settings => "Theme palette, Discord Rich Presence, Last.fm, and updates.",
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SearchTab {
    Songs,
    Albums,
    Artists,
    Playlists,
    Local,
}

impl SearchTab {
    const ALL: [Self; 5] = [
        Self::Songs,
        Self::Albums,
        Self::Artists,
        Self::Playlists,
        Self::Local,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Songs => "Songs",
            Self::Albums => "Albums",
            Self::Artists => "Artists",
            Self::Playlists => "Playlists",
            Self::Local => "Local",
        }
    }

    fn yt_kind(self) -> Option<&'static str> {
        match self {
            Self::Albums => Some("album"),
            Self::Artists => Some("artist"),
            Self::Playlists => Some("playlist"),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecapPeriod {
    Month,
    Year,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsTab {
    Appearance,
    Integrations,
    About,
}

impl SettingsTab {
    const ALL: [Self; 3] = [Self::Appearance, Self::Integrations, Self::About];

    fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Integrations => "Integrations",
            Self::About => "About",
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

#[derive(Clone, Debug)]
struct CollectionItem {
    id: String,
    title: String,
    subtitle: String,
    thumbnail: String,
    kind: String,
}

#[derive(Clone, Debug)]
struct HomeShelf {
    title: String,
    items: Vec<CollectionItem>,
}

#[derive(Clone, Debug)]
struct UpdateNotice {
    version: String,
    url: String,
}

#[derive(Clone, Debug)]
enum ArtworkState {
    Loading,
    Loaded(image::Handle),
    Failed,
}

#[derive(Debug, Clone)]
enum Message {
    Navigate(Page),
    ToggleNowPlaying,
    ClearToast,
    DismissUpdate,

    // Home & YouTube Music
    LoadHomeFeed(String),
    HomeFeedLoaded(Result<Value, String>),
    SelectCategory(String),
    CategoryLoaded(String, Result<Vec<Value>, String>),
    OpenCollection(Page, CollectionItem),
    CollectionLoaded(Result<Value, String>),
    CloseCollection,

    // Search
    SearchChanged(String),
    SearchTabSelected(SearchTab),
    SubmitSearch,
    SearchSongsLoaded(Result<Value, String>),
    SearchCollectionsLoaded(Result<Value, String>),

    // Library & Playlists
    ChooseMusicFolder,
    RescanLibrary,
    LibraryScanComplete(ScanOutcome),
    ToggleFavorite(Track),
    LibraryTabSelected(LibraryTab),
    PlaylistNameChanged(String),
    CreatePlaylist,
    DeletePlaylist(String),
    OpenPlaylist(Option<String>),
    AddCurrentToPlaylist(String),
    RemoveTrackFromPlaylist(String, String),

    // Podcasts
    PodcastSearchChanged(String),
    PodcastSearch,
    PodcastSearchComplete(Result<Value, String>),
    OpenPodcastFeed(String),
    PodcastFeedComplete(Result<Value, String>),
    ClosePodcastFeed,
    SubscribePodcast(Value),
    UnsubscribePodcast(String),

    // Marketplace & Theme
    ApplyTheme(String),
    ToggleAddon(String, String),

    // Playback, Queue, Lyrics, SponsorBlock
    PlayTrack(Track),
    PlayFromList(Vec<Track>, usize),
    TogglePlayback,
    SkipNext,
    SkipPrev,
    SeekChanged(f32),
    VolumeChanged(f32),
    LyricsLoaded(String, Result<Value, String>),
    SponsorBlockLoaded(String, Result<Value, String>),
    PlaybackTick,

    // Recap
    RecapPeriodChanged(RecapPeriod),
    RecapShift(i32),

    // Settings & Integrations
    SettingsTabSelected(SettingsTab),
    ToggleDiscordRpc,
    DiscordResult(Result<Value, String>),
    LastFmUserChanged(String),
    LastFmPassChanged(String),
    LastFmLogin,
    LastFmLoginResult(Result<Value, String>),
    LastFmLogout,
    CheckUpdates,
    UpdatesChecked(Result<Value, String>),
    OpenUrl(String),

    // Artwork
    ArtworkLoaded(String, Option<Vec<u8>>),
}

// ============================================================================
// Native Audio Engine (rodio)
// ============================================================================

#[derive(Default)]
struct AudioEngine {
    output: Option<rodio::MixerDeviceSink>,
    player: Option<rodio::Player>,
}

impl AudioEngine {
    fn play(&mut self, track: &Track) -> Result<(), String> {
        let path = track.path.as_deref().ok_or_else(|| {
            "Online streaming playback is not wired to rodio yet — choose a local track to play audio.".to_string()
        })?;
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

    fn is_finished(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|player| player.empty() && !player.is_paused())
    }
}

// ============================================================================
// Application State
// ============================================================================

struct App {
    store: Option<Arc<Store>>,
    discord_state: Arc<discord::DiscordState>,
    lastfm_state: Arc<lastfm::LastFmState>,

    page: Page,
    show_now_playing: bool,
    library_tab: LibraryTab,
    search_tab: SearchTab,
    settings_tab: SettingsTab,
    theme_mode: ThemeMode,

    // Library & Storage
    tracks: Vec<Track>,
    directories: Vec<String>,
    favorites: Vec<Track>,
    playlists: Vec<Playlist>,
    selected_playlist_id: Option<String>,
    playlist_name: String,
    scanning: bool,
    total_listening_seconds: f64,

    // Home / YTMusic
    home_chips: Vec<(String, String)>,
    home_mood_params: String,
    home_shelves: Vec<HomeShelf>,
    home_loading: bool,
    active_category: String,
    category_tracks: Vec<Track>,
    category_loading: bool,

    // Search & Collection drill-down
    search_query: String,
    search_submitted: String,
    search_tracks: Vec<Track>,
    search_collections: Vec<CollectionItem>,
    search_loading: bool,
    selected_collection: Option<(Page, CollectionItem)>,
    collection_tracks: Vec<Track>,
    collection_loading: bool,

    // Spotify status (read from saved session)
    spotify_connected: bool,
    spotify_user_label: Option<String>,

    // Podcasts
    podcast_subscriptions: Vec<Value>,
    podcast_results: Vec<Value>,
    podcast_feed: Option<Value>,
    podcast_query: String,
    loading_podcasts: bool,

    // Marketplace
    installed_addons: Value,

    // Recap
    recap_period: RecapPeriod,
    recap_offset: i32,
    recap_data: Value,

    // Playback, Queue, Lyrics, SponsorBlock
    audio: AudioEngine,
    queue: Vec<Track>,
    queue_index: Option<usize>,
    current_track: Option<Track>,
    active_play_event_id: Option<String>,
    last_recorded_pos: f32,
    pending_listen_secs: f32,
    lyrics: Option<Value>,
    lyrics_loading: bool,
    sponsor_segments: Vec<(f64, f64, String)>,
    playback_position: f32,
    volume: f32,
    is_playing: bool,

    // Integrations & Updates
    discord_configured: bool,
    discord_rpc_enabled: bool,
    discord_presence_active: bool,
    lastfm_configured: bool,
    lastfm_connected: bool,
    lastfm_username: String,
    lastfm_input_user: String,
    lastfm_input_pass: String,
    lastfm_busy: bool,
    checking_updates: bool,
    update_status: Option<String>,
    update_notice: Option<UpdateNotice>,

    // Artwork cache
    artwork_cache: HashMap<String, ArtworkState>,

    // Toast / status message (message, is_error)
    toast: Option<(String, bool)>,
}

impl App {
    fn palette(&self) -> SignalPalette {
        SignalPalette::for_mode(self.theme_mode)
    }

    fn subscription(&self) -> Subscription<Message> {
        if self.current_track.is_some() {
            iced::time::every(Duration::from_millis(250)).map(|_| Message::PlaybackTick)
        } else {
            Subscription::none()
        }
    }

    fn new() -> (Self, Task<Message>) {
        let discord_state = Arc::new(discord::DiscordState::new());
        let discord_configured = discord::status()["configured"].as_bool().unwrap_or(false);

        let mut app = Self {
            store: None,
            discord_state,
            lastfm_state: Arc::new(lastfm::LastFmState::new(None)),

            page: Page::Home,
            show_now_playing: false,
            library_tab: LibraryTab::Local,
            search_tab: SearchTab::Songs,
            settings_tab: SettingsTab::Appearance,
            theme_mode: ThemeMode::Dark,

            tracks: Vec::new(),
            directories: Vec::new(),
            favorites: Vec::new(),
            playlists: Vec::new(),
            selected_playlist_id: None,
            playlist_name: String::new(),
            scanning: false,
            total_listening_seconds: 0.0,

            home_chips: Vec::new(),
            home_mood_params: String::new(),
            home_shelves: Vec::new(),
            home_loading: true,
            active_category: "trending".to_string(),
            category_tracks: Vec::new(),
            category_loading: true,

            search_query: String::new(),
            search_submitted: String::new(),
            search_tracks: Vec::new(),
            search_collections: Vec::new(),
            search_loading: false,
            selected_collection: None,
            collection_tracks: Vec::new(),
            collection_loading: false,

            spotify_connected: false,
            spotify_user_label: None,

            podcast_subscriptions: Vec::new(),
            podcast_results: Vec::new(),
            podcast_feed: None,
            podcast_query: String::new(),
            loading_podcasts: false,

            installed_addons: json!({"themes": [], "extensions": []}),

            recap_period: RecapPeriod::Month,
            recap_offset: 0,
            recap_data: Value::Null,

            audio: AudioEngine::default(),
            queue: Vec::new(),
            queue_index: None,
            current_track: None,
            active_play_event_id: None,
            last_recorded_pos: 0.0,
            pending_listen_secs: 0.0,
            lyrics: None,
            lyrics_loading: false,
            sponsor_segments: Vec::new(),
            playback_position: 0.0,
            volume: 0.8,
            is_playing: false,

            discord_configured,
            discord_rpc_enabled: true,
            discord_presence_active: false,
            lastfm_configured: false,
            lastfm_connected: false,
            lastfm_username: String::new(),
            lastfm_input_user: String::new(),
            lastfm_input_pass: String::new(),
            lastfm_busy: false,
            checking_updates: false,
            update_status: None,
            update_notice: None,

            artwork_cache: HashMap::new(),
            toast: None,
        };

        match Store::open(data_file()) {
            Ok(store) => {
                if let Ok(session) = store.get_lastfm_session() {
                    let lfm_state = Arc::new(lastfm::LastFmState::new(session));
                    if let Ok(status) = lfm_state.status() {
                        app.lastfm_configured = status["configured"].as_bool().unwrap_or(false);
                        app.lastfm_connected = status["connected"].as_bool().unwrap_or(false);
                        app.lastfm_username =
                            status["username"].as_str().unwrap_or_default().to_string();
                    }
                    app.lastfm_state = lfm_state;
                }
                if let Ok(sp) = store.get_spotify_session() {
                    app.spotify_connected = sp["refreshToken"].is_string()
                        || sp["spDc"].is_string()
                        || sp["accessToken"].is_string();
                    app.spotify_user_label = sp
                        .pointer("/user/displayName")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                }
                match store.get_state() {
                    Ok(state) => {
                        app.directories = string_array(&state["localDirectories"]);
                        app.favorites = decode_array(state["favorites"].clone(), "favorites")
                            .unwrap_or_default();
                        app.playlists = decode_array(state["playlists"].clone(), "playlists")
                            .unwrap_or_default();
                        app.podcast_subscriptions = state["podcastSubscriptions"]
                            .as_array()
                            .cloned()
                            .unwrap_or_default();
                        app.theme_mode = ThemeMode::from_str(
                            state["preferences"]["theme"].as_str().unwrap_or("dark"),
                        );
                        app.volume = state["preferences"]["volume"]
                            .as_f64()
                            .unwrap_or(0.8)
                            .clamp(0.0, 1.0) as f32;
                        app.discord_rpc_enabled = state["preferences"]["discordRpcEnabled"]
                            .as_bool()
                            .unwrap_or(true);
                        app.total_listening_seconds = state["totalListeningSeconds"]
                            .as_f64()
                            .unwrap_or(0.0);
                        app.installed_addons = json!({
                            "themes": state["installedThemes"].as_array().cloned().unwrap_or_default(),
                            "extensions": state["installedExtensions"].as_array().cloned().unwrap_or_default()
                        });
                    }
                    Err(error) => app.toast = Some((error, true)),
                }
                app.store = Some(Arc::new(store));
            }
            Err(error) => app.toast = Some((error, true)),
        }

        app.refresh_recap();

        let mut tasks = vec![
            Task::perform(
                async move { ytmusic::home_feed(&Value::String(String::new())).await },
                Message::HomeFeedLoaded,
            ),
            Task::perform(
                async move { ("trending".to_string(), ytmusic::category("trending").await) },
                |(cat, res)| Message::CategoryLoaded(cat, res),
            ),
            Task::perform(async move { updates::check().await }, Message::UpdatesChecked),
        ];

        if !app.directories.is_empty() {
            app.scanning = true;
            let directories = app.directories.clone();
            tasks.push(Task::perform(
                async move { scan_directories(directories) },
                Message::LibraryScanComplete,
            ));
        }

        (app, Task::batch(tasks))
    }

    fn set_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), is_error));
    }

    fn refresh_recap(&mut self) {
        let Some(store) = &self.store else {
            return;
        };
        let (start_ms, end_ms, _) = recap_period_range(self.recap_period, self.recap_offset);
        if let Ok(recap) = store.get_recap(&json!(start_ms), &json!(end_ms)) {
            self.recap_data = recap;
        }
    }

    fn flush_listening_time(&mut self) {
        if let (Some(store), Some(event_id)) = (&self.store, self.active_play_event_id.clone()) {
            if self.pending_listen_secs >= 1.0 {
                let seconds = self.pending_listen_secs as f64;
                self.pending_listen_secs = 0.0;
                if store
                    .record_listening_time(&json!(event_id), &json!(seconds))
                    .is_ok()
                {
                    self.total_listening_seconds += seconds;
                }
            }
        }
    }

    fn discord_sync_task(&mut self) -> Task<Message> {
        if !self.discord_configured {
            return Task::none();
        }
        let state = Arc::clone(&self.discord_state);
        if !self.discord_rpc_enabled || !self.is_playing {
            if !self.discord_presence_active {
                return Task::none();
            }
            self.discord_presence_active = false;
            return Task::perform(
                async move { discord::set_activity(&state, &Value::Null) },
                Message::DiscordResult,
            );
        }
        let Some(track) = &self.current_track else {
            return Task::none();
        };
        self.discord_presence_active = true;
        let payload = json!({
            "title": track.title,
            "artist": track.artist,
            "album": track.album,
            "thumbnail": track.thumbnail,
            "duration": track.duration,
            "position": self.playback_position,
        });
        Task::perform(
            async move { discord::set_activity(&state, &payload) },
            Message::DiscordResult,
        )
    }

    fn queue_artwork_tasks(&mut self, urls: impl IntoIterator<Item = String>) -> Task<Message> {
        let mut tasks = Vec::new();
        for url in urls {
            if !url.starts_with("https://") && !url.starts_with("http://") {
                continue;
            }
            if self.artwork_cache.contains_key(&url) {
                continue;
            }
            self.artwork_cache.insert(url.clone(), ArtworkState::Loading);
            let req_url = url.clone();
            tasks.push(Task::perform(
                async move {
                    let bytes = fetch_artwork_bytes(&req_url).await;
                    (req_url, bytes)
                },
                |(u, b)| Message::ArtworkLoaded(u, b),
            ));
        }
        Task::batch(tasks)
    }

    fn start_track(&mut self, track: Track) -> Task<Message> {
        self.flush_listening_time();
        match self.audio.play(&track) {
            Ok(()) => {
                self.audio.set_volume(self.volume);
                self.current_track = Some(track.clone());
                self.lyrics = None;
                self.lyrics_loading = true;
                self.sponsor_segments.clear();
                self.playback_position = 0.0;
                self.last_recorded_pos = 0.0;
                self.pending_listen_secs = 0.0;
                self.is_playing = true;
                self.toast = None;

                if let Some(store) = &self.store {
                    if let Ok(value) = serde_json::to_value(&track) {
                        if let Ok(res) = store.record_play(&value) {
                            self.active_play_event_id =
                                res["playEventId"].as_str().map(str::to_string);
                            self.total_listening_seconds =
                                res["totalListeningSeconds"].as_f64().unwrap_or(self.total_listening_seconds);
                        }
                    }
                }

                let track_id = track.id.clone();
                let title = track.title.clone();
                let artist = track.artist.clone();
                let album = track.album.clone();
                let duration = track.duration;
                let source = track.source.clone();
                let art_task = track
                    .thumbnail
                    .clone()
                    .map(|u| self.queue_artwork_tasks([u]))
                    .unwrap_or_else(Task::none);
                let discord_task = self.discord_sync_task();

                let mut tasks = vec![
                    art_task,
                    discord_task,
                    Task::perform(
                        async move {
                            let res = lyrics::get(&[
                                Value::String(title),
                                Value::String(artist),
                                json!(duration),
                            ])
                            .await;
                            (track_id, res)
                        },
                        |(id, res)| Message::LyricsLoaded(id, res),
                    ),
                ];

                if source == "youtube" {
                    let vid = track.id.clone();
                    tasks.push(Task::perform(
                        async move {
                            let res = sponsorblock::get_segments(&Value::String(vid.clone())).await;
                            (vid, res)
                        },
                        |(id, res)| Message::SponsorBlockLoaded(id, res),
                    ));
                }

                if self.lastfm_connected {
                    let lfm = Arc::clone(&self.lastfm_state);
                    let np_payload = json!({
                        "artist": track.artist,
                        "track": track.title,
                        "album": album,
                        "duration": duration.round() as u64,
                    });
                    tasks.push(Task::perform(
                        async move {
                            let _ = lastfm::update_now_playing(&lfm, &np_payload).await;
                        },
                        |_| Message::ClearToast,
                    ));
                }

                Task::batch(tasks)
            }
            Err(error) => {
                self.set_toast(error, true);
                Task::none()
            }
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(page) => {
                self.page = page;
                self.show_now_playing = false;
                if page == Page::Recap {
                    self.refresh_recap();
                }
            }
            Message::ToggleNowPlaying => {
                if self.current_track.is_some() {
                    self.show_now_playing = !self.show_now_playing;
                }
            }
            Message::ClearToast => self.toast = None,
            Message::DismissUpdate => self.update_notice = None,

            // Home / YouTube Music
            Message::LoadHomeFeed(mood) => {
                self.home_mood_params = mood.clone();
                self.home_loading = true;
                return Task::perform(
                    async move { ytmusic::home_feed(&Value::String(mood)).await },
                    Message::HomeFeedLoaded,
                );
            }
            Message::HomeFeedLoaded(result) => {
                self.home_loading = false;
                match result {
                    Ok(value) => {
                        self.home_chips = value["chips"]
                            .as_array()
                            .map(|items| {
                                items
                                    .iter()
                                    .filter_map(|c| {
                                        let label = c["label"].as_str()?.to_string();
                                        let params = c["params"].as_str().unwrap_or_default().to_string();
                                        Some((label, params))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        self.home_shelves = parse_home_shelves(&value["shelves"]);
                        let urls: Vec<String> = self
                            .home_shelves
                            .iter()
                            .flat_map(|s| s.items.iter().map(|i| i.thumbnail.clone()))
                            .take(24)
                            .collect();
                        return self.queue_artwork_tasks(urls);
                    }
                    Err(error) => self.set_toast(format!("Home feed unavailable: {error}"), true),
                }
            }
            Message::SelectCategory(cat) => {
                self.active_category = cat.clone();
                self.category_loading = true;
                return Task::perform(
                    async move { (cat.clone(), ytmusic::category(&cat).await) },
                    |(cat, res)| Message::CategoryLoaded(cat, res),
                );
            }
            Message::CategoryLoaded(cat, result) => {
                if self.active_category != cat {
                    return Task::none();
                }
                self.category_loading = false;
                match result {
                    Ok(items) => {
                        self.category_tracks = items
                            .iter()
                            .filter_map(track_from_yt)
                            .collect();
                        let urls: Vec<String> = self
                            .category_tracks
                            .iter()
                            .filter_map(|t| t.thumbnail.clone())
                            .take(20)
                            .collect();
                        return self.queue_artwork_tasks(urls);
                    }
                    Err(error) => self.set_toast(format!("Could not load category: {error}"), true),
                }
            }
            Message::OpenCollection(origin, item) => {
                self.selected_collection = Some((origin, item.clone()));
                self.collection_tracks.clear();
                self.collection_loading = true;
                let id = item.id;
                let art_task = self.queue_artwork_tasks([item.thumbnail]);
                return Task::batch([
                    art_task,
                    Task::perform(
                        async move { ytmusic::collection_tracks(&Value::String(id)).await },
                        Message::CollectionLoaded,
                    ),
                ]);
            }
            Message::CollectionLoaded(result) => {
                self.collection_loading = false;
                match result {
                    Ok(val) => {
                        self.collection_tracks = val
                            .as_array()
                            .map(|items| items.iter().filter_map(track_from_yt).collect())
                            .unwrap_or_default();
                    }
                    Err(error) => self.set_toast(error, true),
                }
            }
            Message::CloseCollection => {
                self.selected_collection = None;
                self.collection_tracks.clear();
            }

            // Search
            Message::SearchChanged(q) => self.search_query = q,
            Message::SearchTabSelected(tab) => {
                self.search_tab = tab;
                self.selected_collection = None;
                if !self.search_submitted.is_empty() && tab != SearchTab::Local {
                    return self.run_search();
                }
            }
            Message::SubmitSearch => {
                self.selected_collection = None;
                self.search_submitted = self.search_query.trim().to_string();
                if self.search_tab != SearchTab::Local && !self.search_submitted.is_empty() {
                    return self.run_search();
                }
            }
            Message::SearchSongsLoaded(result) => {
                self.search_loading = false;
                match result {
                    Ok(val) => {
                        self.search_tracks = val
                            .as_array()
                            .map(|items| items.iter().filter_map(track_from_yt).collect())
                            .unwrap_or_default();
                        let urls: Vec<String> = self
                            .search_tracks
                            .iter()
                            .filter_map(|t| t.thumbnail.clone())
                            .take(20)
                            .collect();
                        return self.queue_artwork_tasks(urls);
                    }
                    Err(error) => self.set_toast(error, true),
                }
            }
            Message::SearchCollectionsLoaded(result) => {
                self.search_loading = false;
                match result {
                    Ok(val) => {
                        let kind = self.search_tab.yt_kind().unwrap_or("album").to_string();
                        self.search_collections = val
                            .as_array()
                            .map(|items| {
                                items
                                    .iter()
                                    .filter_map(|item| collection_from_value(item, &kind))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let urls: Vec<String> = self
                            .search_collections
                            .iter()
                            .map(|c| c.thumbnail.clone())
                            .take(20)
                            .collect();
                        return self.queue_artwork_tasks(urls);
                    }
                    Err(error) => self.set_toast(error, true),
                }
            }

            // Library & Playlists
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
            Message::RescanLibrary => {
                if self.directories.is_empty() {
                    self.set_toast("Add a music folder first.", false);
                    return Task::none();
                }
                self.tracks.clear();
                self.scanning = true;
                let dirs = self.directories.clone();
                return Task::perform(
                    async move { scan_directories(dirs) },
                    Message::LibraryScanComplete,
                );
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
                if outcome.errors.is_empty() {
                    self.set_toast(format!("Library ready · {} local tracks.", self.tracks.len()), false);
                } else {
                    self.set_toast(format!("Scan warnings: {}", outcome.errors.join("; ")), true);
                }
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
                        }
                        Err(error) => self.set_toast(error, true),
                    }
                }
            }
            Message::LibraryTabSelected(tab) => {
                self.library_tab = tab;
                if tab != LibraryTab::Playlists {
                    self.selected_playlist_id = None;
                }
            }
            Message::PlaylistNameChanged(name) => self.playlist_name = name,
            Message::CreatePlaylist => {
                let name = self.playlist_name.trim().to_string();
                if name.is_empty() {
                    self.set_toast("Enter a playlist name.", true);
                } else if let Some(store) = &self.store {
                    match store
                        .create_playlist(&json!(name))
                        .and_then(|value| decode_array(value, "playlists"))
                    {
                        Ok(playlists) => {
                            self.playlists = playlists;
                            self.playlist_name.clear();
                            self.set_toast(format!("Created playlist “{name}”."), false);
                        }
                        Err(error) => self.set_toast(error, true),
                    }
                }
            }
            Message::DeletePlaylist(id) => {
                if let Some(store) = &self.store {
                    match store
                        .delete_playlist(&json!(id))
                        .and_then(|value| decode_array(value, "playlists"))
                    {
                        Ok(playlists) => {
                            self.playlists = playlists;
                            if self.selected_playlist_id.as_deref() == Some(id.as_str()) {
                                self.selected_playlist_id = None;
                            }
                            self.set_toast("Playlist deleted.", false);
                        }
                        Err(error) => self.set_toast(error, true),
                    }
                }
            }
            Message::OpenPlaylist(id) => self.selected_playlist_id = id,
            Message::AddCurrentToPlaylist(playlist_id) => {
                let Some(track) = self.current_track.clone() else {
                    self.set_toast("Play a track first to add it to a playlist.", false);
                    return Task::none();
                };
                if let Some(store) = &self.store {
                    match serde_json::to_value(&track)
                        .map_err(|e| e.to_string())
                        .and_then(|v| store.add_track_to_playlist(&json!(playlist_id), &v))
                        .and_then(|v| decode_array(v, "playlists"))
                    {
                        Ok(playlists) => {
                            self.playlists = playlists;
                            self.set_toast(format!("Added “{}” to playlist.", track.title), false);
                        }
                        Err(error) => self.set_toast(error, true),
                    }
                }
            }
            Message::RemoveTrackFromPlaylist(playlist_id, track_id) => {
                if let Some(store) = &self.store {
                    match store
                        .remove_track_from_playlist(&json!(playlist_id), &json!(track_id))
                        .and_then(|v| decode_array(v, "playlists"))
                    {
                        Ok(playlists) => self.playlists = playlists,
                        Err(error) => self.set_toast(error, true),
                    }
                }
            }

            // Podcasts
            Message::PodcastSearchChanged(q) => self.podcast_query = q,
            Message::PodcastSearch => {
                let query = self.podcast_query.trim().to_string();
                if query.is_empty() {
                    self.set_toast("Enter a podcast name or RSS feed URL.", true);
                    return Task::none();
                }
                self.loading_podcasts = true;
                if query.starts_with("http://") || query.starts_with("https://") {
                    return Task::perform(
                        async move { podcasts::get_feed(&Value::String(query)).await },
                        Message::PodcastFeedComplete,
                    );
                }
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
                        let urls: Vec<String> = self
                            .podcast_results
                            .iter()
                            .filter_map(|s| s["artwork"].as_str().map(str::to_string))
                            .take(20)
                            .collect();
                        return self.queue_artwork_tasks(urls);
                    }
                    Err(error) => self.set_toast(error, true),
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
                    Ok(feed) => self.podcast_feed = Some(feed),
                    Err(error) => self.set_toast(error, true),
                }
            }
            Message::ClosePodcastFeed => self.podcast_feed = None,
            Message::SubscribePodcast(show) => {
                if let Some(store) = &self.store {
                    match store.update_podcast_subscription(&show, true) {
                        Ok(subscriptions) => {
                            self.podcast_subscriptions =
                                subscriptions.as_array().cloned().unwrap_or_default();
                            self.set_toast("Subscribed to podcast.", false);
                        }
                        Err(error) => self.set_toast(error, true),
                    }
                }
            }
            Message::UnsubscribePodcast(feed_url) => {
                if let Some(store) = &self.store {
                    match store.update_podcast_subscription(&json!(feed_url), false) {
                        Ok(subscriptions) => {
                            self.podcast_subscriptions =
                                subscriptions.as_array().cloned().unwrap_or_default();
                            self.set_toast("Unsubscribed from podcast.", false);
                        }
                        Err(error) => self.set_toast(error, true),
                    }
                }
            }

            // Marketplace & Theme
            Message::ApplyTheme(mode) => {
                self.theme_mode = ThemeMode::from_str(&mode);
                if let Some(store) = &self.store {
                    if let Err(error) = store.save_preferences(&json!({"theme": self.theme_mode.as_str()})) {
                        self.set_toast(error, true);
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
                        Err(error) => self.set_toast(error, true),
                    }
                }
            }

            // Playback & Queue
            Message::PlayTrack(track) => {
                self.queue = vec![track.clone()];
                self.queue_index = Some(0);
                return self.start_track(track);
            }
            Message::PlayFromList(list, index) => {
                if let Some(track) = list.get(index).cloned() {
                    self.queue = list;
                    self.queue_index = Some(index);
                    return self.start_track(track);
                }
            }
            Message::TogglePlayback => match self.audio.toggle() {
                Ok(playing) => {
                    self.is_playing = playing;
                    if !playing {
                        self.flush_listening_time();
                    }
                    return self.discord_sync_task();
                }
                Err(error) => self.set_toast(error, true),
            },
            Message::SkipNext => {
                if let Some(idx) = self.queue_index {
                    if idx + 1 < self.queue.len() {
                        let next = self.queue[idx + 1].clone();
                        self.queue_index = Some(idx + 1);
                        return self.start_track(next);
                    }
                }
            }
            Message::SkipPrev => {
                if self.playback_position > 4.0 {
                    if self.audio.seek(0.0).is_ok() {
                        self.playback_position = 0.0;
                        return self.discord_sync_task();
                    }
                } else if let Some(idx) = self.queue_index {
                    if idx > 0 {
                        let prev = self.queue[idx - 1].clone();
                        self.queue_index = Some(idx - 1);
                        return self.start_track(prev);
                    }
                }
            }
            Message::SeekChanged(seconds) => match self.audio.seek(seconds) {
                Ok(()) => {
                    self.playback_position = seconds;
                    self.last_recorded_pos = seconds;
                    return self.discord_sync_task();
                }
                Err(error) => self.set_toast(error, true),
            },
            Message::VolumeChanged(volume) => {
                self.volume = volume.clamp(0.0, 1.0);
                self.audio.set_volume(self.volume);
                if let Some(store) = &self.store {
                    let _ = store.save_preferences(&json!({"volume": self.volume}));
                }
            }
            Message::LyricsLoaded(track_id, result) => {
                if self.current_track.as_ref().map(|t| t.id.as_str()) == Some(track_id.as_str()) {
                    self.lyrics_loading = false;
                    if let Ok(lyrics) = result {
                        self.lyrics = Some(lyrics);
                    }
                }
            }
            Message::SponsorBlockLoaded(video_id, result) => {
                if self.current_track.as_ref().map(|t| t.id.as_str()) == Some(video_id.as_str()) {
                    if let Ok(val) = result {
                        self.sponsor_segments = val
                            .as_array()
                            .map(|items| {
                                items
                                    .iter()
                                    .filter_map(|s| {
                                        Some((
                                            s["start"].as_f64()?,
                                            s["end"].as_f64()?,
                                            s["category"].as_str().unwrap_or("sponsor").to_string(),
                                        ))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                    }
                }
            }
            Message::PlaybackTick => {
                let pos = self.audio.position();
                let playing = self.audio.is_playing();
                if playing && pos > self.last_recorded_pos {
                    let delta = (pos - self.last_recorded_pos).min(2.0);
                    self.pending_listen_secs += delta;
                    if self.pending_listen_secs >= 10.0 {
                        self.flush_listening_time();
                    }
                }
                self.last_recorded_pos = pos;
                self.playback_position = pos;
                self.is_playing = playing;

                if self.audio.is_finished() {
                    self.flush_listening_time();
                    if let Some(idx) = self.queue_index {
                        if idx + 1 < self.queue.len() {
                            let next = self.queue[idx + 1].clone();
                            self.queue_index = Some(idx + 1);
                            return self.start_track(next);
                        }
                    }
                }
            }

            // Recap
            Message::RecapPeriodChanged(period) => {
                self.recap_period = period;
                self.recap_offset = 0;
                self.refresh_recap();
            }
            Message::RecapShift(delta) => {
                self.recap_offset = (self.recap_offset + delta).min(0);
                self.refresh_recap();
            }

            // Settings & Integrations
            Message::SettingsTabSelected(tab) => self.settings_tab = tab,
            Message::ToggleDiscordRpc => {
                self.discord_rpc_enabled = !self.discord_rpc_enabled;
                if let Some(store) = &self.store {
                    let _ = store.save_preferences(
                        &json!({"discordRpcEnabled": self.discord_rpc_enabled}),
                    );
                }
                return self.discord_sync_task();
            }
            Message::DiscordResult(res) => {
                if let Err(err) = res {
                    self.discord_presence_active = false;
                    self.set_toast(format!("Discord RPC: {err}"), true);
                }
            }
            Message::LastFmUserChanged(u) => self.lastfm_input_user = u,
            Message::LastFmPassChanged(p) => self.lastfm_input_pass = p,
            Message::LastFmLogin => {
                let Some(store) = self.store.clone() else {
                    return Task::none();
                };
                let lfm = Arc::clone(&self.lastfm_state);
                let user = self.lastfm_input_user.trim().to_string();
                let pass = self.lastfm_input_pass.clone();
                if user.is_empty() || pass.is_empty() {
                    self.set_toast("Enter your Last.fm username and password.", true);
                    return Task::none();
                }
                self.lastfm_busy = true;
                return Task::perform(
                    async move {
                        lastfm::login(&lfm, &store, &Value::String(user), &Value::String(pass)).await
                    },
                    Message::LastFmLoginResult,
                );
            }
            Message::LastFmLoginResult(res) => {
                self.lastfm_busy = false;
                match res {
                    Ok(payload) => {
                        self.lastfm_connected = payload["connected"].as_bool().unwrap_or(false);
                        self.lastfm_username =
                            payload["username"].as_str().unwrap_or_default().to_string();
                        self.lastfm_input_pass.clear();
                        self.set_toast(
                            format!("Signed in to Last.fm as {}.", self.lastfm_username),
                            false,
                        );
                    }
                    Err(err) => self.set_toast(err, true),
                }
            }
            Message::LastFmLogout => {
                if let Some(store) = &self.store {
                    if let Err(err) = lastfm::logout(&self.lastfm_state, store) {
                        self.set_toast(err, true);
                    } else {
                        self.lastfm_connected = false;
                        self.lastfm_username.clear();
                        self.set_toast("Signed out of Last.fm.", false);
                    }
                }
            }
            Message::CheckUpdates => {
                self.checking_updates = true;
                self.update_status = None;
                return Task::perform(async move { updates::check().await }, Message::UpdatesChecked);
            }
            Message::UpdatesChecked(res) => {
                self.checking_updates = false;
                match res {
                    Ok(val) => {
                        if val["hasUpdate"].as_bool().unwrap_or(false) {
                            let ver = val["latestVersion"].as_str().unwrap_or_default().to_string();
                            let url = val["url"].as_str().unwrap_or_default().to_string();
                            self.update_status = Some(format!("TuneRust v{ver} is available."));
                            if !ver.is_empty() && !url.is_empty() {
                                self.update_notice = Some(UpdateNotice { version: ver, url });
                            }
                        } else {
                            self.update_status = Some("You are running the latest version.".to_string());
                        }
                    }
                    Err(err) => self.update_status = Some(format!("Update check failed: {err}")),
                }
            }
            Message::OpenUrl(url) => {
                let _ = open_url(&url);
            }

            // Artwork
            Message::ArtworkLoaded(url, bytes) => {
                let state = match bytes {
                    Some(data) => ArtworkState::Loaded(image::Handle::from_bytes(data)),
                    None => ArtworkState::Failed,
                };
                self.artwork_cache.insert(url, state);
            }
        }
        Task::none()
    }

    fn run_search(&mut self) -> Task<Message> {
        let q = self.search_submitted.clone();
        self.search_loading = true;
        if let Some(kind) = self.search_tab.yt_kind() {
            let kind_str = kind.to_string();
            Task::perform(
                async move {
                    ytmusic::search_collections(&Value::String(q), &Value::String(kind_str)).await
                },
                Message::SearchCollectionsLoaded,
            )
        } else {
            Task::perform(
                async move { ytmusic::search(&Value::String(q)).await },
                Message::SearchSongsLoaded,
            )
        }
    }

    fn persist_directories(&mut self) {
        if let Some(store) = &self.store {
            if let Err(error) = store.save_directories(&json!(self.directories)) {
                self.set_toast(error, true);
            }
        }
    }

    // ========================================================================
    // Rendering Shell & Components
    // ========================================================================

    fn view(&self) -> Element<'_, Message> {
        let p = self.palette();

        let body: Element<'_, Message> = if self.show_now_playing {
            self.now_playing_view(p)
        } else {
            let header = self.page_header(p);
            let main_content = scrollable(
                column![header, self.page_view(p)]
                    .spacing(22)
                    .padding([24, 28])
                    .width(Length::Fill),
            )
            .style(scrollable_style(p))
            .height(Length::Fill);

            container(main_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.surface)),
                    ..container::Style::default()
                })
                .into()
        };

        let toast_banner = self.toast_view(p);
        let update_banner = self.update_banner_view(p);

        let right_col = column![toast_banner, update_banner, body]
            .width(Length::Fill)
            .height(Length::Fill);

        let shell = row![
            self.sidebar_view(p),
            vertical_rule(1).style(move |_| iced::widget::rule::Style {
                color: with_alpha(p.outline_variant, 0.55),
                width: 1,
                radius: border::Radius::from(0.0),
                fill_mode: iced::widget::rule::FillMode::Full,
            }),
            right_col,
        ]
        .height(Length::Fill);

        let mut root = column![shell];
        if self.current_track.is_some() {
            root = root.push(horizontal_rule(1).style(move |_| iced::widget::rule::Style {
                color: with_alpha(p.outline_variant, 0.6),
                width: 1,
                radius: border::Radius::from(0.0),
                fill_mode: iced::widget::rule::FillMode::Full,
            }));
            root = root.push(self.player_bar(p));
        }

        container(root)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.surface)),
                text_color: Some(p.on_surface),
                ..container::Style::default()
            })
            .into()
    }

    fn sidebar_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let brand_mark = container(text("TR").size(15).color(p.primary))
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(40.0))
            .center_x(Length::Fixed(40.0))
            .center_y(Length::Fixed(40.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(p.primary, 0.12))),
                border: Border {
                    color: with_alpha(p.primary, 0.35),
                    width: 1.0,
                    radius: border::Radius::from(12.0),
                },
                shadow: Shadow {
                    color: with_alpha(p.primary, 0.15),
                    offset: Vector::new(0.0, 0.0),
                    blur_radius: 14.0,
                },
                text_color: Some(p.primary),
            });

        let brand = row![
            brand_mark,
            column![
                text("TuneRust").size(17).color(p.on_surface),
                text("PERSONAL AUDIO SYSTEM")
                    .size(8)
                    .color(p.on_surface_variant),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .padding([12, 10]);

        let mut nav = column![brand].spacing(4);
        for page in Page::ALL {
            let active = self.page == page && !self.show_now_playing;
            let indicator = container(text(""))
                .width(Length::Fixed(3.0))
                .height(Length::Fixed(18.0))
                .style(move |_| container::Style {
                    background: if active {
                        Some(Background::Color(p.primary))
                    } else {
                        None
                    },
                    border: Border {
                        radius: border::Radius::from(2.0),
                        ..Border::default()
                    },
                    ..container::Style::default()
                });
            let label = row![
                indicator,
                text(page.label())
                    .size(14)
                    .color(if active { p.primary } else { p.on_surface_variant }),
            ]
            .spacing(10)
            .align_y(Alignment::Center);

            nav = nav.push(
                button(label)
                    .width(Length::Fill)
                    .padding([10, 10])
                    .style(ghost_button_style(p, active))
                    .on_press(Message::Navigate(page)),
            );
        }

        let eq_bars = row(EQ_BAR_HEIGHTS
            .into_iter()
            .map(|h| {
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(if self.is_playing { h } else { (h * 0.45).max(4.0) }))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(with_alpha(
                            p.primary,
                            if self.is_playing { 0.85 } else { 0.4 },
                        ))),
                        border: Border {
                            radius: border::Radius::from(999.0),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    })
                    .into()
            })
            .collect::<Vec<Element<'_, Message>>>())
        .spacing(3)
        .align_y(Alignment::End)
        .height(Length::Fixed(22.0));

        let status_dot = container(text(""))
            .width(Length::Fixed(7.0))
            .height(Length::Fixed(7.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.secondary)),
                border: Border {
                    radius: border::Radius::from(999.0),
                    ..Border::default()
                },
                ..container::Style::default()
            });

        let footer = column![
            horizontal_rule(1).style(move |_| iced::widget::rule::Style {
                color: with_alpha(p.outline_variant, 0.45),
                width: 1,
                radius: border::Radius::from(0.0),
                fill_mode: iced::widget::rule::FillMode::Full,
            }),
            row![
                status_dot,
                text(if self.is_playing {
                    "PLAYING AUDIO"
                } else {
                    "AUDIO CORE READY"
                })
                .size(9)
                .color(p.on_surface_variant),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
            eq_bars,
            row![
                text("SYSTEM").size(9).color(with_alpha(p.on_surface_variant, 0.7)),
                horizontal_space(),
                text(format!("v{APP_VERSION}"))
                    .size(9)
                    .color(with_alpha(p.on_surface_variant, 0.7)),
            ],
        ]
        .spacing(8)
        .padding([8, 6]);

        let sidebar_body = column![nav, iced::widget::vertical_space(), footer]
            .height(Length::Fill)
            .padding([14, 12]);

        container(sidebar_body)
            .width(Length::Fixed(232.0))
            .height(Length::Fill)
            .style(move |_| sidebar_style(p))
            .into()
    }

    fn page_header(&self, p: SignalPalette) -> Element<'_, Message> {
        column![
            text(self.page.kicker().to_uppercase())
                .size(10)
                .color(p.primary),
            row![
                text(self.page.label()).size(30).color(p.on_surface),
                text(".").size(30).color(p.primary),
            ]
            .align_y(Alignment::End),
            text(self.page.description())
                .size(13)
                .color(p.on_surface_variant),
        ]
        .spacing(4)
        .into()
    }

    fn toast_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let Some((msg, is_error)) = &self.toast else {
            return container(text("")).height(Length::Shrink).into();
        };
        let msg = msg.clone();
        let is_err = *is_error;
        let bg = if is_err {
            p.error_container
        } else {
            p.primary_container
        };
        let fg = if is_err {
            p.on_error_container
        } else {
            p.on_primary_container
        };
        let border_c = if is_err { p.error } else { p.primary };
        container(
            row![
                text(msg).size(12).color(fg).width(Length::Fill),
                button(text("Dismiss").size(11).color(fg))
                    .padding([4, 10])
                    .style(ghost_button_style(p, false))
                    .on_press(Message::ClearToast),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([8, 16])
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: with_alpha(border_c, 0.35),
                width: 1.0,
                radius: border::Radius::from(0.0),
            },
            ..container::Style::default()
        })
        .into()
    }

    fn update_banner_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let Some(notice) = &self.update_notice else {
            return container(text("")).height(Length::Shrink).into();
        };
        let url = notice.url.clone();
        let version = notice.version.clone();
        container(
            row![
                text(format!("TuneRust v{version} is available."))
                    .size(12)
                    .color(p.on_primary_container)
                    .width(Length::Fill),
                button(text("View release").size(11))
                    .padding([4, 12])
                    .style(primary_button_style(p, 8.0))
                    .on_press(Message::OpenUrl(url)),
                button(text("×").size(14).color(p.on_primary_container))
                    .padding([2, 8])
                    .style(ghost_button_style(p, false))
                    .on_press(Message::DismissUpdate),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([8, 16])
        .style(move |_| container::Style {
            background: Some(Background::Color(p.primary_container)),
            border: Border {
                color: with_alpha(p.primary, 0.3),
                width: 1.0,
                radius: border::Radius::from(0.0),
            },
            ..container::Style::default()
        })
        .into()
    }

    fn artwork_box(&self, url: Option<&str>, size: f32, p: SignalPalette) -> Element<'_, Message> {
        let content: Element<'_, Message> = match url.and_then(|u| self.artwork_cache.get(u)) {
            Some(ArtworkState::Loaded(handle)) => image(handle.clone())
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .content_fit(iced::ContentFit::Cover)
                .into(),
            _ => text("♫")
                .size((size * 0.38).max(13.0))
                .color(p.primary)
                .into(),
        };
        container(content)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .center_x(Length::Fixed(size))
            .center_y(Length::Fixed(size))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.surface_container_highest)),
                border: Border {
                    color: with_alpha(p.outline_variant, 0.55),
                    width: 1.0,
                    radius: border::Radius::from((size * 0.2).clamp(8.0, 16.0)),
                },
                ..container::Style::default()
            })
            .into()
    }

    fn page_view(&self, p: SignalPalette) -> Element<'_, Message> {
        if let Some((origin, item)) = &self.selected_collection {
            if *origin == self.page {
                return self.collection_detail_view(item, p);
            }
        }
        match self.page {
            Page::Home => self.home_view(p),
            Page::Search => self.search_view(p),
            Page::Spotify => self.spotify_view(p),
            Page::Recap => self.recap_view(p),
            Page::Library => self.library_view(p),
            Page::Podcasts => self.podcasts_view(p),
            Page::Marketplace => self.marketplace_view(p),
            Page::Settings => self.settings_view(p),
        }
    }

    // ========================================================================
    // Pages
    // ========================================================================

    fn home_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let hero = container(
            row![
                column![
                    text("LIVE AUDIO WORKSPACE").size(10).color(p.primary),
                    text("Your music, zero noise.")
                        .size(28)
                        .color(p.on_surface),
                    text("Stream YouTube Music feeds, manage local FLAC/MP3 folders, and track private listening recaps.")
                        .size(13)
                        .color(p.on_surface_variant),
                    row![
                        button(text("Search catalog").size(13))
                            .padding([10, 18])
                            .style(primary_button_style(p, 10.0))
                            .on_press(Message::Navigate(Page::Search)),
                        button(text("Open Library").size(13))
                            .padding([10, 16])
                            .style(secondary_button_style(p, false))
                            .on_press(Message::Navigate(Page::Library)),
                        button(text(if self.home_loading { "Refreshing…" } else { "Refresh Feed" }).size(13))
                            .padding([10, 16])
                            .style(secondary_button_style(p, false))
                            .on_press(Message::LoadHomeFeed(self.home_mood_params.clone())),
                    ]
                    .spacing(10),
                ]
                .spacing(12)
                .width(Length::Fill),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([24, 26])
        .style(move |_| hero_style(p));

        let stats = row![
            self.stat_panel("LOCAL TRACKS", self.tracks.len().to_string(), p.primary, p),
            self.stat_panel("FAVORITES", self.favorites.len().to_string(), p.secondary, p),
            self.stat_panel("PLAYLISTS", self.playlists.len().to_string(), p.tertiary, p),
            self.stat_panel(
                "LISTEN TIME",
                format_duration_short(self.total_listening_seconds),
                p.on_surface,
                p,
            ),
        ]
        .spacing(12);

        let mut content = column![hero, stats].spacing(22);

        // Mood chips from live YTMusic feed
        if !self.home_chips.is_empty() {
            let mut chip_row = row![button(text("All").size(12))
                .padding([6, 14])
                .style(secondary_button_style(p, self.home_mood_params.is_empty()))
                .on_press(Message::LoadHomeFeed(String::new()))]
            .spacing(8);
            for (label, params) in self.home_chips.iter().take(7) {
                let active = self.home_mood_params == *params;
                chip_row = chip_row.push(
                    button(text(label.clone()).size(12))
                        .padding([6, 14])
                        .style(secondary_button_style(p, active))
                        .on_press(Message::LoadHomeFeed(params.clone())),
                );
            }
            content = content.push(
                scrollable(chip_row)
                    .direction(scrollable::Direction::Horizontal(
                        scrollable::Scrollbar::new().width(0).scroller_width(0),
                    ))
                    .style(scrollable_style(p)),
            );
        }

        // Live YTMusic shelves
        for shelf in self.home_shelves.iter().take(3) {
            content = content.push(text(shelf.title.clone()).size(18).color(p.on_surface));
            let mut items_row = row![].spacing(12);
            for item in shelf.items.iter().take(6) {
                items_row = items_row.push(self.shelf_card(item, Page::Home, p));
            }
            content = content.push(
                scrollable(items_row)
                    .direction(scrollable::Direction::Horizontal(
                        scrollable::Scrollbar::new().width(3).scroller_width(3),
                    ))
                    .style(scrollable_style(p)),
            );
        }

        // Category pills + live tracks
        let mut cat_pills = row![].spacing(8);
        for (id, label) in FALLBACK_CATEGORIES {
            let active = self.active_category == id;
            cat_pills = cat_pills.push(
                button(text(label).size(12))
                    .padding([6, 12])
                    .style(secondary_button_style(p, active))
                    .on_press(Message::SelectCategory(id.to_string())),
            );
        }
        content = content.push(text("Live Charts").size(18).color(p.on_surface));
        content = content.push(cat_pills);

        if self.category_loading {
            content = content.push(
                text("Loading tracks…")
                    .size(13)
                    .color(p.on_surface_variant),
            );
        } else if !self.category_tracks.is_empty() {
            let list = self.category_tracks.clone();
            let mut rows = column![].spacing(6);
            for (idx, track) in self.category_tracks.iter().take(8).enumerate() {
                rows = rows.push(self.track_row(track, list.clone(), idx, p));
            }
            content = content.push(rows);
        }

        // Local recently added
        content = content.push(text("Local Library").size(18).color(p.on_surface));
        if self.tracks.is_empty() {
            content = content.push(
                container(
                    row![
                        column![
                            text("No local folders yet").size(15).color(p.on_surface),
                            text("Add a music folder to play FLAC, MP3, WAV, M4A, OGG, and Opus natively via rodio.")
                                .size(12)
                                .color(p.on_surface_variant),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        button(text("Add Folder").size(12))
                            .padding([8, 16])
                            .style(primary_button_style(p, 10.0))
                            .on_press(Message::ChooseMusicFolder),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(12),
                )
                .width(Length::Fill)
                .padding(18)
                .style(move |_| card_style(p, 14.0)),
            );
        } else {
            let list = self.tracks.clone();
            let mut rows = column![].spacing(6);
            for (idx, track) in self.tracks.iter().take(6).enumerate() {
                rows = rows.push(self.track_row(track, list.clone(), idx, p));
            }
            content = content.push(rows);
        }

        content.into()
    }

    fn shelf_card(&self, item: &CollectionItem, origin: Page, p: SignalPalette) -> Element<'_, Message> {
        let on_press = if item.kind == "song" {
            Message::PlayTrack(Track {
                id: item.id.clone(),
                title: item.title.clone(),
                artist: item.subtitle.clone(),
                album: None,
                thumbnail: Some(item.thumbnail.clone()),
                duration: 0.0,
                source: "youtube".to_string(),
                path: None,
            })
        } else {
            Message::OpenCollection(origin, item.clone())
        };

        button(
            column![
                self.artwork_box(Some(&item.thumbnail), 124.0, p),
                text(limit_chars(&item.title, 22))
                    .size(13)
                    .color(p.on_surface),
                text(limit_chars(&item.subtitle, 24))
                    .size(11)
                    .color(p.on_surface_variant),
            ]
            .spacing(6)
            .width(Length::Fixed(132.0)),
        )
        .padding(10)
        .style(secondary_button_style(p, false))
        .on_press(on_press)
        .into()
    }

    fn collection_detail_view(&self, item: &CollectionItem, p: SignalPalette) -> Element<'_, Message> {
        let list = self.collection_tracks.clone();
        let mut content = column![
            button(text("← Back").size(12).color(p.primary))
                .padding([6, 12])
                .style(ghost_button_style(p, false))
                .on_press(Message::CloseCollection),
            container(
                row![
                    self.artwork_box(Some(&item.thumbnail), 96.0, p),
                    column![
                        text(item.kind.to_uppercase()).size(10).color(p.primary),
                        text(item.title.clone()).size(24).color(p.on_surface),
                        text(item.subtitle.clone())
                            .size(13)
                            .color(p.on_surface_variant),
                    ]
                    .spacing(6)
                    .width(Length::Fill),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(18)
            .style(move |_| card_style(p, 16.0)),
        ]
        .spacing(16);

        if self.collection_loading {
            content = content.push(text("Loading tracks…").size(13).color(p.on_surface_variant));
        } else {
            let mut rows = column![].spacing(6);
            for (idx, track) in self.collection_tracks.iter().enumerate() {
                rows = rows.push(self.track_row(track, list.clone(), idx, p));
            }
            content = content.push(rows);
        }
        content.into()
    }

    fn search_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let search_bar = row![
            text_input(
                "Search songs, albums, artists, playlists, or local files…",
                &self.search_query,
            )
            .padding([11, 14])
            .style(input_style(p))
            .on_input(Message::SearchChanged)
            .on_submit(Message::SubmitSearch)
            .width(Length::Fill),
            button(text(if self.search_loading { "Searching…" } else { "Search" }).size(13))
                .padding([11, 20])
                .style(primary_button_style(p, 10.0))
                .on_press(Message::SubmitSearch),
        ]
        .spacing(10);

        let tabs = row(SearchTab::ALL
            .into_iter()
            .map(|tab| {
                button(text(tab.label()).size(12))
                    .padding([7, 14])
                    .style(secondary_button_style(p, self.search_tab == tab))
                    .on_press(Message::SearchTabSelected(tab))
                    .into()
            })
            .collect::<Vec<Element<'_, Message>>>())
        .spacing(8);

        let mut content = column![search_bar, tabs].spacing(16);

        match self.search_tab {
            SearchTab::Local => {
                let query = self.search_query.trim().to_lowercase();
                let matches: Vec<Track> = self
                    .tracks
                    .iter()
                    .filter(|t| {
                        query.is_empty()
                            || t.title.to_lowercase().contains(&query)
                            || t.artist.to_lowercase().contains(&query)
                            || t.album
                                .as_deref()
                                .unwrap_or_default()
                                .to_lowercase()
                                .contains(&query)
                    })
                    .cloned()
                    .collect();
                content = content.push(
                    text(format!("{} local matches", matches.len()))
                        .size(12)
                        .color(p.on_surface_variant),
                );
                let mut rows = column![].spacing(6);
                for (idx, track) in matches.iter().enumerate() {
                    rows = rows.push(self.track_row(track, matches.clone(), idx, p));
                }
                content = content.push(rows);
            }
            SearchTab::Songs => {
                if self.search_loading {
                    content = content.push(text("Searching YouTube Music…").size(13).color(p.on_surface_variant));
                } else if self.search_tracks.is_empty() {
                    content = content.push(
                        text("Enter a query above to search YouTube Music songs.")
                            .size(13)
                            .color(p.on_surface_variant),
                    );
                } else {
                    let list = self.search_tracks.clone();
                    let mut rows = column![].spacing(6);
                    for (idx, track) in self.search_tracks.iter().enumerate() {
                        rows = rows.push(self.track_row(track, list.clone(), idx, p));
                    }
                    content = content.push(rows);
                }
            }
            _ => {
                if self.search_loading {
                    content = content.push(text("Searching collections…").size(13).color(p.on_surface_variant));
                } else if self.search_collections.is_empty() {
                    content = content.push(
                        text("Submit a search query to browse albums, artists, or playlists.")
                            .size(13)
                            .color(p.on_surface_variant),
                    );
                } else {
                    let mut cards = column![].spacing(8);
                    for item in &self.search_collections {
                        cards = cards.push(
                            button(
                                row![
                                    self.artwork_box(Some(&item.thumbnail), 52.0, p),
                                    column![
                                        text(item.title.clone()).size(14).color(p.on_surface),
                                        text(item.subtitle.clone())
                                            .size(12)
                                            .color(p.on_surface_variant),
                                    ]
                                    .spacing(3)
                                    .width(Length::Fill),
                                    text(item.kind.to_uppercase()).size(10).color(p.primary),
                                ]
                                .spacing(12)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding(10)
                            .style(secondary_button_style(p, false))
                            .on_press(Message::OpenCollection(Page::Search, item.clone())),
                        );
                    }
                    content = content.push(cards);
                }
            }
        }

        content.into()
    }

    fn spotify_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let status_label = if self.spotify_connected {
            format!(
                "Saved session detected{}",
                self.spotify_user_label
                    .as_deref()
                    .map(|u| format!(" ({u})"))
                    .unwrap_or_default()
            )
        } else {
            "Not connected".to_string()
        };

        container(
            column![
                text("SPOTIFY BRIDGE STATUS").size(10).color(p.primary),
                text(status_label).size(18).color(p.on_surface),
                text("Native OAuth / Web Player sign-in for the standalone Iced 1.3 build is next on the roadmap. Existing saved credentials remain safely stored in library-data.json.")
                    .size(13)
                    .color(p.on_surface_variant),
            ]
            .spacing(10),
        )
        .width(Length::Fill)
        .padding(22)
        .style(move |_| card_style(p, 16.0))
        .into()
    }

    fn recap_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let (_, _, period_label) = recap_period_range(self.recap_period, self.recap_offset);

        let toggle = container(
            row![
                button(text("Month").size(12))
                    .padding([6, 14])
                    .style(if self.recap_period == RecapPeriod::Month {
                        primary_button_style_boxed(p, 8.0)
                    } else {
                        ghost_button_style_boxed(p)
                    })
                    .on_press(Message::RecapPeriodChanged(RecapPeriod::Month)),
                button(text("Year").size(12))
                    .padding([6, 14])
                    .style(if self.recap_period == RecapPeriod::Year {
                        primary_button_style_boxed(p, 8.0)
                    } else {
                        ghost_button_style_boxed(p)
                    })
                    .on_press(Message::RecapPeriodChanged(RecapPeriod::Year)),
            ]
            .spacing(4),
        )
        .padding(4)
        .style(move |_| card_style(p, 10.0));

        let nav_bar = container(
            row![
                button(text("← Prev").size(12))
                    .padding([6, 12])
                    .style(ghost_button_style(p, false))
                    .on_press(Message::RecapShift(-1)),
                horizontal_space(),
                text(period_label.to_uppercase()).size(12).color(p.on_surface),
                horizontal_space(),
                button(text("Next →").size(12))
                    .padding([6, 12])
                    .style(ghost_button_style(p, false))
                    .on_press_maybe(if self.recap_offset < 0 {
                        Some(Message::RecapShift(1))
                    } else {
                        None
                    }),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(move |_| card_style(p, 12.0));

        let plays = self.recap_data["playCount"].as_u64().unwrap_or(0);
        let listen_secs = self.recap_data["listeningSeconds"].as_f64().unwrap_or(0.0);
        let unique_tracks = self.recap_data["uniqueTracks"].as_u64().unwrap_or(0);
        let unique_artists = self.recap_data["uniqueArtists"].as_u64().unwrap_or(0);

        let stats = row![
            self.stat_panel("PLAYS", plays.to_string(), p.primary, p),
            self.stat_panel(
                "LISTENING TIME",
                format_duration_short(listen_secs),
                p.secondary,
                p,
            ),
            self.stat_panel("UNIQUE TRACKS", unique_tracks.to_string(), p.tertiary, p),
            self.stat_panel("UNIQUE ARTISTS", unique_artists.to_string(), p.on_surface, p),
        ]
        .spacing(12);

        let mut top_tracks_col = column![text("Top Tracks").size(16).color(p.on_surface)].spacing(8);
        if let Some(items) = self.recap_data["topTracks"].as_array() {
            if items.is_empty() {
                top_tracks_col = top_tracks_col.push(
                    text("No listening events recorded for this period yet.")
                        .size(12)
                        .color(p.on_surface_variant),
                );
            } else {
                for (i, item) in items.iter().take(10).enumerate() {
                    let title = item["title"].as_str().unwrap_or("Unknown").to_string();
                    let artist = item["artist"].as_str().unwrap_or("Unknown").to_string();
                    let count = item["plays"].as_u64().unwrap_or(0);
                    top_tracks_col = top_tracks_col.push(
                        row![
                            text(format!("{:02}", i + 1)).size(12).color(p.primary),
                            column![
                                text(title).size(13).color(p.on_surface),
                                text(artist).size(11).color(p.on_surface_variant),
                            ]
                            .width(Length::Fill),
                            text(format!("{count} plays"))
                                .size(12)
                                .color(p.on_surface_variant),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    );
                }
            }
        }

        let mut top_artists_col = column![text("Top Artists").size(16).color(p.on_surface)].spacing(8);
        if let Some(items) = self.recap_data["topArtists"].as_array() {
            if items.is_empty() {
                top_artists_col = top_artists_col.push(
                    text("Play tracks to build your artist breakdown.")
                        .size(12)
                        .color(p.on_surface_variant),
                );
            } else {
                for (i, item) in items.iter().take(10).enumerate() {
                    let name = item["name"].as_str().unwrap_or("Unknown").to_string();
                    let count = item["plays"].as_u64().unwrap_or(0);
                    top_artists_col = top_artists_col.push(
                        row![
                            text(format!("{:02}", i + 1)).size(12).color(p.secondary),
                            text(name).size(13).color(p.on_surface).width(Length::Fill),
                            text(format!("{count} plays"))
                                .size(12)
                                .color(p.on_surface_variant),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    );
                }
            }
        }

        let panels = row![
            container(top_tracks_col)
                .width(Length::FillPortion(1))
                .padding(18)
                .style(move |_| card_style(p, 14.0)),
            container(top_artists_col)
                .width(Length::FillPortion(1))
                .padding(18)
                .style(move |_| card_style(p, 14.0)),
        ]
        .spacing(14);

        column![row![horizontal_space(), toggle], nav_bar, stats, panels]
            .spacing(16)
            .into()
    }

    fn library_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let actions = row![
            button(text("Add Music Folder").size(12))
                .padding([9, 16])
                .style(primary_button_style(p, 10.0))
                .on_press(Message::ChooseMusicFolder),
            button(text(if self.scanning { "Scanning…" } else { "Rescan" }).size(12))
                .padding([9, 14])
                .style(secondary_button_style(p, false))
                .on_press(Message::RescanLibrary),
            horizontal_space(),
            text(format!("{} folders · {} tracks", self.directories.len(), self.tracks.len()))
                .size(12)
                .color(p.on_surface_variant),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let tabs = row(LibraryTab::ALL
            .into_iter()
            .map(|tab| {
                let count = match tab {
                    LibraryTab::Local => self.tracks.len(),
                    LibraryTab::Favorites => self.favorites.len(),
                    LibraryTab::Playlists => self.playlists.len(),
                };
                button(text(format!("{} ({count})", tab.label())).size(12))
                    .padding([7, 14])
                    .style(secondary_button_style(p, self.library_tab == tab))
                    .on_press(Message::LibraryTabSelected(tab))
                    .into()
            })
            .collect::<Vec<Element<'_, Message>>>())
        .spacing(8);

        let mut content = column![actions, tabs].spacing(16);

        match self.library_tab {
            LibraryTab::Local => {
                if self.tracks.is_empty() {
                    content = content.push(
                        container(
                            text("No local music yet. Add a folder to scan FLAC, MP3, WAV, OGG, M4A, AAC, and Opus files.")
                                .size(13)
                                .color(p.on_surface_variant),
                        )
                        .width(Length::Fill)
                        .padding(20)
                        .style(move |_| card_style(p, 14.0)),
                    );
                } else {
                    let list = self.tracks.clone();
                    let mut rows = column![].spacing(6);
                    for (idx, track) in self.tracks.iter().enumerate() {
                        rows = rows.push(self.track_row(track, list.clone(), idx, p));
                    }
                    content = content.push(rows);
                }
            }
            LibraryTab::Favorites => {
                if self.favorites.is_empty() {
                    content = content.push(
                        text("Tap the heart icon on any track to save it here.")
                            .size(13)
                            .color(p.on_surface_variant),
                    );
                } else {
                    let list = self.favorites.clone();
                    let mut rows = column![].spacing(6);
                    for (idx, track) in self.favorites.iter().enumerate() {
                        rows = rows.push(self.track_row(track, list.clone(), idx, p));
                    }
                    content = content.push(rows);
                }
            }
            LibraryTab::Playlists => {
                if let Some(pid) = &self.selected_playlist_id {
                    if let Some(pl) = self.playlists.iter().find(|pl| &pl.id == pid) {
                        let pl_id = pl.id.clone();
                        let tracks = pl.tracks.clone();
                        let mut view = column![
                            row![
                                button(text("← Playlists").size(12).color(p.primary))
                                    .padding([6, 12])
                                    .style(ghost_button_style(p, false))
                                    .on_press(Message::OpenPlaylist(None)),
                                horizontal_space(),
                                button(text("Add current track").size(12))
                                    .padding([6, 14])
                                    .style(secondary_button_style(p, false))
                                    .on_press(Message::AddCurrentToPlaylist(pl_id.clone())),
                                button(text("Delete").size(12))
                                    .padding([6, 14])
                                    .style(danger_button_style(p))
                                    .on_press(Message::DeletePlaylist(pl_id.clone())),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                            text(pl.name.clone()).size(22).color(p.on_surface),
                            text(format!("{} tracks", pl.tracks.len()))
                                .size(12)
                                .color(p.on_surface_variant),
                        ]
                        .spacing(12);
                        for (idx, track) in tracks.iter().enumerate() {
                            view = view.push(
                                row![
                                    container(self.track_row(track, tracks.clone(), idx, p))
                                        .width(Length::Fill),
                                    button(text("Remove").size(11))
                                        .padding([6, 10])
                                        .style(danger_button_style(p))
                                        .on_press(Message::RemoveTrackFromPlaylist(
                                            pl_id.clone(),
                                            track.id.clone(),
                                        )),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                            );
                        }
                        content = content.push(view);
                        return content.into();
                    }
                }

                content = content.push(
                    row![
                        text_input("New playlist name…", &self.playlist_name)
                            .padding([10, 14])
                            .style(input_style(p))
                            .on_input(Message::PlaylistNameChanged)
                            .on_submit(Message::CreatePlaylist)
                            .width(Length::Fill),
                        button(text("Create").size(12))
                            .padding([10, 18])
                            .style(primary_button_style(p, 10.0))
                            .on_press(Message::CreatePlaylist),
                    ]
                    .spacing(10),
                );
                if self.playlists.is_empty() {
                    content = content.push(
                        text("Create a playlist to organize your music.")
                            .size(13)
                            .color(p.on_surface_variant),
                    );
                } else {
                    let mut list = column![].spacing(8);
                    for pl in &self.playlists {
                        let pl_id = pl.id.clone();
                        list = list.push(
                            container(
                                row![
                                    column![
                                        text(pl.name.clone()).size(15).color(p.on_surface),
                                        text(format!("{} tracks", pl.tracks.len()))
                                            .size(12)
                                            .color(p.on_surface_variant),
                                    ]
                                    .width(Length::Fill),
                                    button(text("Open").size(12))
                                        .padding([6, 14])
                                        .style(secondary_button_style(p, false))
                                        .on_press(Message::OpenPlaylist(Some(pl_id.clone()))),
                                    button(text("Delete").size(12))
                                        .padding([6, 12])
                                        .style(danger_button_style(p))
                                        .on_press(Message::DeletePlaylist(pl_id)),
                                ]
                                .spacing(10)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding([12, 16])
                            .style(move |_| card_style(p, 12.0)),
                        );
                    }
                    content = content.push(list);
                }
            }
        }

        content.into()
    }

    fn podcasts_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let mut content = column![row![
            text_input(
                "Search Apple Podcasts or paste an RSS feed URL…",
                &self.podcast_query,
            )
            .padding([10, 14])
            .style(input_style(p))
            .on_input(Message::PodcastSearchChanged)
            .on_submit(Message::PodcastSearch)
            .width(Length::Fill),
            button(text(if self.loading_podcasts { "Loading…" } else { "Search" }).size(12))
                .padding([10, 18])
                .style(primary_button_style(p, 10.0))
                .on_press(Message::PodcastSearch),
        ]
        .spacing(10)]
        .spacing(16);

        if let Some(feed) = &self.podcast_feed {
            let show = &feed["show"];
            content = content.push(
                button(text("← Back to Podcasts").size(12).color(p.primary))
                    .padding([6, 12])
                    .style(ghost_button_style(p, false))
                    .on_press(Message::ClosePodcastFeed),
            );
            content = content.push(
                container(
                    column![
                        text(show["title"].as_str().unwrap_or("Podcast").to_string())
                            .size(22)
                            .color(p.on_surface),
                        text(show["author"].as_str().unwrap_or("Unknown creator").to_string())
                            .size(13)
                            .color(p.on_surface_variant),
                    ]
                    .spacing(4),
                )
                .width(Length::Fill)
                .padding(18)
                .style(move |_| card_style(p, 14.0)),
            );
            if let Some(episodes) = feed["episodes"].as_array() {
                let mut ep_col = column![].spacing(8);
                for ep in episodes.iter().take(40) {
                    ep_col = ep_col.push(
                        container(
                            column![
                                text(ep["title"].as_str().unwrap_or("Untitled episode").to_string())
                                    .size(13)
                                    .color(p.on_surface),
                                text(ep["pubDate"].as_str().unwrap_or_default().to_string())
                                    .size(11)
                                    .color(p.on_surface_variant),
                            ]
                            .spacing(3),
                        )
                        .width(Length::Fill)
                        .padding([10, 14])
                        .style(move |_| card_style(p, 10.0)),
                    );
                }
                content = content.push(ep_col);
            }
        } else {
            for show in &self.podcast_results {
                let feed_url = show["feedUrl"].as_str().unwrap_or_default().to_string();
                let is_sub = self
                    .podcast_subscriptions
                    .iter()
                    .any(|item| item["feedUrl"].as_str() == Some(&feed_url));
                content = content.push(
                    container(
                        row![
                            self.artwork_box(show["artwork"].as_str(), 48.0, p),
                            column![
                                text(show["title"].as_str().unwrap_or("Podcast").to_string())
                                    .size(14)
                                    .color(p.on_surface),
                                text(show["author"].as_str().unwrap_or("Unknown creator").to_string())
                                    .size(12)
                                    .color(p.on_surface_variant),
                            ]
                            .spacing(3)
                            .width(Length::Fill),
                            button(text("Episodes").size(12))
                                .padding([6, 12])
                                .style(secondary_button_style(p, false))
                                .on_press(Message::OpenPodcastFeed(feed_url.clone())),
                            button(text(if is_sub { "Subscribed" } else { "Subscribe" }).size(12))
                                .padding([6, 12])
                                .style(secondary_button_style(p, is_sub))
                                .on_press(Message::SubscribePodcast(show.clone())),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([10, 14])
                    .style(move |_| card_style(p, 12.0)),
                );
            }
        }

        if !self.podcast_subscriptions.is_empty() {
            content = content.push(text("Subscriptions").size(17).color(p.on_surface));
            for show in &self.podcast_subscriptions {
                let feed_url = show["feedUrl"].as_str().unwrap_or_default().to_string();
                content = content.push(
                    container(
                        row![
                            text(show["title"].as_str().unwrap_or("Podcast").to_string())
                                .size(13)
                                .color(p.on_surface)
                                .width(Length::Fill),
                            button(text("Open").size(12))
                                .padding([5, 12])
                                .style(secondary_button_style(p, false))
                                .on_press(Message::OpenPodcastFeed(feed_url.clone())),
                            button(text("Remove").size(12))
                                .padding([5, 12])
                                .style(danger_button_style(p))
                                .on_press(Message::UnsubscribePodcast(feed_url)),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([10, 14])
                    .style(move |_| card_style(p, 12.0)),
                );
            }
        }
        content.into()
    }

    fn marketplace_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let items = marketplace::catalog();
        let mut content = column![].spacing(10);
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
                .is_some_and(|arr| arr.iter().any(|e| e.as_str() == Some(&id)));
                let action_label = if kind == "theme" {
                    if self.theme_mode.as_str() == id {
                        "Active"
                    } else {
                        "Apply Theme"
                    }
                } else if installed {
                    "Uninstall"
                } else {
                    "Install"
                };
                content = content.push(
                    container(
                        row![
                            column![
                                row![
                                    text(item["name"].as_str().unwrap_or("Package").to_string())
                                        .size(15)
                                        .color(p.on_surface),
                                    text(kind.to_uppercase()).size(9).color(p.primary),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                                text(item["description"].as_str().unwrap_or_default().to_string())
                                    .size(12)
                                    .color(p.on_surface_variant),
                            ]
                            .spacing(4)
                            .width(Length::Fill),
                            button(text(action_label).size(12))
                                .padding([7, 14])
                                .style(secondary_button_style(p, installed || self.theme_mode.as_str() == id))
                                .on_press(if kind == "theme" {
                                    Message::ApplyTheme(id)
                                } else {
                                    Message::ToggleAddon(id, kind)
                                }),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([14, 18])
                    .style(move |_| card_style(p, 14.0)),
                );
            }
        }
        content.into()
    }

    fn settings_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let tabs = row(SettingsTab::ALL
            .into_iter()
            .map(|tab| {
                button(text(tab.label()).size(12))
                    .padding([7, 14])
                    .style(secondary_button_style(p, self.settings_tab == tab))
                    .on_press(Message::SettingsTabSelected(tab))
                    .into()
            })
            .collect::<Vec<Element<'_, Message>>>())
        .spacing(8);

        let body: Element<'_, Message> = match self.settings_tab {
            SettingsTab::Appearance => {
                let swatches = row([ThemeMode::Dark, ThemeMode::Amoled, ThemeMode::Light]
                    .into_iter()
                    .map(|mode| {
                        let sp = SignalPalette::for_mode(mode);
                        let active = self.theme_mode == mode;
                        button(
                            column![
                                row![
                                    swatch_dot(sp.surface),
                                    swatch_dot(sp.primary),
                                    swatch_dot(sp.secondary),
                                    swatch_dot(sp.tertiary),
                                ]
                                .spacing(6),
                                text(mode.label())
                                    .size(13)
                                    .color(if active { p.primary } else { p.on_surface }),
                            ]
                            .spacing(10),
                        )
                        .padding(16)
                        .width(Length::FillPortion(1))
                        .style(secondary_button_style(p, active))
                        .on_press(Message::ApplyTheme(mode.as_str().to_string()))
                        .into()
                    })
                    .collect::<Vec<Element<'_, Message>>>())
                .spacing(12);

                container(
                    column![
                        text("Theme Palette").size(16).color(p.on_surface),
                        text("Instant native theme switching with Signal Dark, AMOLED Black, and Clean Light.")
                            .size(12)
                            .color(p.on_surface_variant),
                        swatches,
                    ]
                    .spacing(14),
                )
                .width(Length::Fill)
                .padding(20)
                .style(move |_| card_style(p, 14.0))
                .into()
            }
            SettingsTab::Integrations => {
                let discord_card = container(
                    row![
                        column![
                            text("Discord Rich Presence").size(15).color(p.on_surface),
                            text(if self.discord_configured {
                                "Show your current track and progress on Discord."
                            } else {
                                "Set DISCORD_CLIENT_ID at build or runtime to enable."
                            })
                            .size(12)
                            .color(p.on_surface_variant),
                        ]
                        .spacing(3)
                        .width(Length::Fill),
                        button(
                            text(if !self.discord_configured {
                                "Not Configured"
                            } else if self.discord_rpc_enabled {
                                "Enabled"
                            } else {
                                "Disabled"
                            })
                            .size(12),
                        )
                        .padding([7, 14])
                        .style(secondary_button_style(
                            p,
                            self.discord_configured && self.discord_rpc_enabled,
                        ))
                        .on_press_maybe(if self.discord_configured {
                            Some(Message::ToggleDiscordRpc)
                        } else {
                            None
                        }),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(18)
                .style(move |_| card_style(p, 14.0));

                let lastfm_body: Element<'_, Message> = if self.lastfm_connected {
                    row![
                        text(format!("Connected as {}", self.lastfm_username))
                            .size(13)
                            .color(p.primary)
                            .width(Length::Fill),
                        button(text("Sign out").size(12))
                            .padding([7, 14])
                            .style(danger_button_style(p))
                            .on_press(Message::LastFmLogout),
                    ]
                    .align_y(Alignment::Center)
                    .into()
                } else {
                    column![
                        text_input("Last.fm username", &self.lastfm_input_user)
                            .padding([9, 12])
                            .style(input_style(p))
                            .on_input(Message::LastFmUserChanged),
                        text_input("Last.fm password", &self.lastfm_input_pass)
                            .secure(true)
                            .padding([9, 12])
                            .style(input_style(p))
                            .on_input(Message::LastFmPassChanged)
                            .on_submit(Message::LastFmLogin),
                        button(text(if self.lastfm_busy { "Signing in…" } else { "Sign in to Last.fm" }).size(12))
                            .padding([8, 16])
                            .style(primary_button_style(p, 10.0))
                            .on_press_maybe(if self.lastfm_configured && !self.lastfm_busy {
                                Some(Message::LastFmLogin)
                            } else {
                                None
                            }),
                    ]
                    .spacing(10)
                    .into()
                };

                let lastfm_card = container(
                    column![
                        text("Last.fm Scrobbling").size(15).color(p.on_surface),
                        text(if self.lastfm_configured {
                            "Automatically send Now Playing updates to Last.fm."
                        } else {
                            "LASTFM_API_KEY and LASTFM_SECRET are not configured in this build."
                        })
                        .size(12)
                        .color(p.on_surface_variant),
                        lastfm_body,
                    ]
                    .spacing(12),
                )
                .width(Length::Fill)
                .padding(18)
                .style(move |_| card_style(p, 14.0));

                column![discord_card, lastfm_card].spacing(14).into()
            }
            SettingsTab::About => container(
                column![
                    text(format!("TuneRust v{APP_VERSION}")).size(18).color(p.on_surface),
                    text("Native Rust desktop music player built with Iced 0.13 + rodio.")
                        .size(13)
                        .color(p.on_surface_variant),
                    text(format!("Data file: {}", data_file().display()))
                        .size(11)
                        .color(p.on_surface_variant),
                    text("License: GPL-3.0-only")
                        .size(12)
                        .color(p.on_surface_variant),
                    row![
                        button(text(if self.checking_updates { "Checking…" } else { "Check for Updates" }).size(12))
                            .padding([8, 16])
                            .style(primary_button_style(p, 10.0))
                            .on_press(Message::CheckUpdates),
                        text(self.update_status.as_deref().unwrap_or(""))
                            .size(12)
                            .color(p.primary),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                ]
                .spacing(10),
            )
            .width(Length::Fill)
            .padding(20)
            .style(move |_| card_style(p, 14.0))
            .into(),
        };

        column![tabs, body].spacing(16).into()
    }

    // ========================================================================
    // Shared Track Row, MiniPlayer, and Now Playing Overlay
    // ========================================================================

    fn stat_panel<'a>(
        &self,
        label: &'a str,
        value: String,
        accent: Color,
        p: SignalPalette,
    ) -> Element<'a, Message> {
        container(
            column![
                text(label).size(9).color(p.on_surface_variant),
                text(value).size(22).color(accent),
            ]
            .spacing(6),
        )
        .width(Length::FillPortion(1))
        .padding([14, 16])
        .style(move |_| stat_card_style(p))
        .into()
    }

    fn track_row(
        &self,
        track: &Track,
        queue_list: Vec<Track>,
        index: usize,
        p: SignalPalette,
    ) -> Element<'_, Message> {
        let is_current = self.current_track.as_ref().map(|t| t.id.as_str()) == Some(&track.id);
        let is_favorite = self.favorites.iter().any(|f| f.id == track.id);
        container(
            row![
                self.artwork_box(track.thumbnail.as_deref(), 40.0, p),
                column![
                    text(track.title.clone())
                        .size(13)
                        .color(if is_current { p.primary } else { p.on_surface }),
                    text(format!(
                        "{} · {}",
                        track.artist,
                        track.album.as_deref().unwrap_or(if track.source == "youtube" {
                            "YouTube Music"
                        } else {
                            "Local file"
                        })
                    ))
                    .size(11)
                    .color(p.on_surface_variant),
                ]
                .spacing(2)
                .width(Length::Fill),
                text(format_time(track.duration as f32))
                    .size(11)
                    .color(p.on_surface_variant),
                button(text(if is_current && self.is_playing { "❚❚" } else { "▶" }).size(11))
                    .padding([6, 11])
                    .style(if is_current {
                        primary_button_style_boxed(p, 8.0)
                    } else {
                        secondary_button_style_boxed(p, false)
                    })
                    .on_press(Message::PlayFromList(queue_list, index)),
                button(text(if is_favorite { "♥" } else { "♡" }).size(14).color(if is_favorite {
                    p.primary
                } else {
                    p.on_surface_variant
                }))
                .padding([5, 9])
                .style(ghost_button_style(p, false))
                .on_press(Message::ToggleFavorite(track.clone())),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(move |_| container::Style {
            background: Some(Background::Color(if is_current {
                with_alpha(p.primary, 0.08)
            } else {
                p.surface_container
            })),
            border: Border {
                color: if is_current {
                    with_alpha(p.primary, 0.35)
                } else {
                    with_alpha(p.outline_variant, 0.45)
                },
                width: 1.0,
                radius: border::Radius::from(12.0),
            },
            ..container::Style::default()
        })
        .into()
    }

    fn player_bar(&self, p: SignalPalette) -> Element<'_, Message> {
        let Some(track) = &self.current_track else {
            return container(text("")).into();
        };
        let duration = (track.duration as f32).max(1.0);
        let is_fav = self.favorites.iter().any(|f| f.id == track.id);

        let seek_bar = slider(
            0.0..=duration,
            self.playback_position.min(duration),
            Message::SeekChanged,
        )
        .style(slider_style(p, true));

        let track_btn = button(
            row![
                self.artwork_box(track.thumbnail.as_deref(), 42.0, p),
                column![
                    text(limit_chars(&track.title, 34)).size(13).color(p.on_surface),
                    text(limit_chars(&track.artist, 34))
                        .size(11)
                        .color(p.on_surface_variant),
                ]
                .spacing(2),
                text(if self.show_now_playing { "▾" } else { "▴" })
                    .size(13)
                    .color(p.on_surface_variant),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([4, 6])
        .style(ghost_button_style(p, false))
        .on_press(Message::ToggleNowPlaying);

        let controls = row![
            button(text("⏮").size(14))
                .padding([8, 10])
                .style(ghost_button_style(p, false))
                .on_press(Message::SkipPrev),
            button(text(if self.is_playing { "❚❚" } else { "▶" }).size(14))
                .width(Length::Fixed(40.0))
                .height(Length::Fixed(40.0))
                .style(primary_button_style(p, 999.0))
                .on_press(Message::TogglePlayback),
            button(text("⏭").size(14))
                .padding([8, 10])
                .style(ghost_button_style(p, false))
                .on_press(Message::SkipNext),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let bar = row![
            container(track_btn).width(Length::FillPortion(2)),
            controls,
            row![
                horizontal_space(),
                button(text(if is_fav { "♥" } else { "♡" }).size(15).color(if is_fav {
                    p.primary
                } else {
                    p.on_surface_variant
                }))
                .padding([6, 8])
                .style(ghost_button_style(p, false))
                .on_press(Message::ToggleFavorite(track.clone())),
                text(format!(
                    "{} / {}",
                    format_time(self.playback_position),
                    format_time(track.duration as f32)
                ))
                .size(11)
                .color(p.on_surface_variant),
                text("VOL").size(9).color(p.on_surface_variant),
                slider(0.0..=1.0, self.volume, Message::VolumeChanged)
                    .width(Length::Fixed(92.0))
                    .style(slider_style(p, false)),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::FillPortion(2)),
        ]
        .spacing(14)
        .align_y(Alignment::Center)
        .padding([10, 18]);

        container(column![seek_bar, bar].spacing(0))
            .width(Length::Fill)
            .style(move |_| player_bar_style(p))
            .into()
    }

    fn now_playing_view(&self, p: SignalPalette) -> Element<'_, Message> {
        let Some(track) = &self.current_track else {
            return container(text("")).into();
        };

        let left = column![
            self.artwork_box(track.thumbnail.as_deref(), 260.0, p),
            text(track.title.clone()).size(22).color(p.on_surface),
            text(track.artist.clone()).size(14).color(p.on_surface_variant),
            text(track.album.as_deref().unwrap_or("Single").to_string())
                .size(12)
                .color(with_alpha(p.on_surface_variant, 0.8)),
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .width(Length::FillPortion(2));

        let mut lyrics_col = column![
            text("SYNCED LYRICS").size(10).color(p.primary),
        ]
        .spacing(10);

        if let Some(lyrics) = &self.lyrics {
            let synced = lyrics["synced"].as_array().cloned().unwrap_or_default();
            if synced.is_empty() {
                let plain = lyrics["plain"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("No lyrics found for this track.");
                lyrics_col = lyrics_col.push(text(plain).size(14).color(p.on_surface_variant));
            } else {
                let active = current_lyric_index(&synced, self.playback_position);
                for (i, line) in synced.iter().enumerate() {
                    let ts = line["time"].as_f64().unwrap_or(0.0) as f32;
                    let txt = line["text"].as_str().unwrap_or_default().to_string();
                    let is_active = Some(i) == active;
                    lyrics_col = lyrics_col.push(
                        button(
                            text(txt)
                                .size(if is_active { 20 } else { 15 })
                                .color(if is_active {
                                    p.primary
                                } else {
                                    p.on_surface_variant
                                }),
                        )
                        .width(Length::Fill)
                        .padding([4, 8])
                        .style(ghost_button_style(p, is_active))
                        .on_press(Message::SeekChanged(ts)),
                    );
                }
            }
        } else {
            lyrics_col = lyrics_col.push(
                text(if self.lyrics_loading {
                    "Looking up lyrics via LRCLIB…"
                } else {
                    "Lyrics unavailable for this track."
                })
                .size(14)
                .color(p.on_surface_variant),
            );
        }

        let right = scrollable(lyrics_col.padding([8, 4]))
            .style(scrollable_style(p))
            .width(Length::FillPortion(3))
            .height(Length::Fill);

        container(
            column![
                row![
                    text("NOW PLAYING").size(10).color(p.primary),
                    horizontal_space(),
                    button(text("Close ▾").size(12))
                        .padding([6, 14])
                        .style(secondary_button_style(p, false))
                        .on_press(Message::ToggleNowPlaying),
                ]
                .align_y(Alignment::Center),
                row![left, right].spacing(32).height(Length::Fill),
            ]
            .spacing(20)
            .padding([24, 32])
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| hero_style(p))
        .into()
    }
}

// Helper wrappers for conditional `button::Style` closures sharing a concrete return type.
fn primary_button_style_boxed(
    p: SignalPalette,
    radius: f32,
) -> Box<dyn Fn(&Theme, button::Status) -> button::Style> {
    Box::new(primary_button_style(p, radius))
}

fn secondary_button_style_boxed(
    p: SignalPalette,
    active: bool,
) -> Box<dyn Fn(&Theme, button::Status) -> button::Style> {
    Box::new(secondary_button_style(p, active))
}

fn ghost_button_style_boxed(
    p: SignalPalette,
) -> Box<dyn Fn(&Theme, button::Status) -> button::Style> {
    Box::new(ghost_button_style(p, false))
}

fn swatch_dot<'a>(color: Color) -> Element<'a, Message> {
    container(text(""))
        .width(Length::Fixed(18.0))
        .height(Length::Fixed(18.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                color: rgba(255, 255, 255, 0.2),
                width: 1.0,
                radius: border::Radius::from(999.0),
            },
            ..container::Style::default()
        })
        .into()
}

// ============================================================================
// Utilities & Data Helpers
// ============================================================================

fn format_time(seconds: f32) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn format_duration_short(seconds: f64) -> String {
    if seconds < 60.0 {
        format!("{}s", seconds.round() as u64)
    } else if seconds < 3600.0 {
        format!("{}m", (seconds / 60.0).round() as u64)
    } else {
        format!("{:.1}h", seconds / 3600.0)
    }
}

fn limit_chars(value: &str, max: usize) -> String {
    let mut chars = value.chars();
    let collected: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

async fn fetch_artwork_bytes(url: &str) -> Option<Vec<u8>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .ok()?;
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.bytes().await.ok().map(|b| b.to_vec())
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

fn parse_home_shelves(value: &Value) -> Vec<HomeShelf> {
    let Some(shelves) = value.as_array() else {
        return Vec::new();
    };
    shelves
        .iter()
        .filter_map(|shelf| {
            let title = shelf["title"].as_str()?.to_string();
            let items = shelf["items"]
                .as_array()?
                .iter()
                .filter_map(|item| {
                    let kind = item["kind"].as_str().unwrap_or("song");
                    collection_from_value(item, kind)
                })
                .collect::<Vec<_>>();
            if items.is_empty() {
                None
            } else {
                Some(HomeShelf { title, items })
            }
        })
        .collect()
}

fn collection_from_value(item: &Value, default_kind: &str) -> Option<CollectionItem> {
    let id = item["id"].as_str()?.to_string();
    let title = item["title"].as_str().unwrap_or("Untitled").to_string();
    let subtitle = item["subtitle"]
        .as_str()
        .or_else(|| item["artist"].as_str())
        .unwrap_or_default()
        .to_string();
    let thumbnail = item["thumbnail"].as_str().unwrap_or_default().to_string();
    let kind = item["kind"].as_str().unwrap_or(default_kind).to_string();
    Some(CollectionItem {
        id,
        title,
        subtitle,
        thumbnail,
        kind,
    })
}

fn track_from_yt(item: &Value) -> Option<Track> {
    let id = item["id"].as_str()?.to_string();
    Some(Track {
        id,
        title: item["title"].as_str().unwrap_or("Unknown").to_string(),
        artist: item["artist"].as_str().unwrap_or("Unknown").to_string(),
        album: item["album"].as_str().map(str::to_string),
        thumbnail: item["thumbnail"].as_str().map(str::to_string),
        duration: item["duration"].as_f64().unwrap_or(0.0),
        source: "youtube".to_string(),
        path: None,
    })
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

fn current_lyric_index(lines: &[Value], position: f32) -> Option<usize> {
    lines
        .iter()
        .enumerate()
        .take_while(|(_, line)| line["time"].as_f64().unwrap_or_default() <= position as f64)
        .map(|(index, _)| index)
        .last()
}

// Howard Hinnant civil-date conversion (zero-dependency calendar math for Recap).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let d = d as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn month_name(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Unknown",
    }
}

fn recap_period_range(period: RecapPeriod, offset: i32) -> (i64, i64, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let (year, month, _) = civil_from_days(secs.div_euclid(86_400));
    match period {
        RecapPeriod::Year => {
            let y = year + i64::from(offset);
            let start = days_from_civil(y, 1, 1) * 86_400_000;
            let end = days_from_civil(y + 1, 1, 1) * 86_400_000;
            (start, end, y.to_string())
        }
        RecapPeriod::Month => {
            let total_months = year * 12 + (month as i64 - 1) + i64::from(offset);
            let y = total_months.div_euclid(12);
            let m = total_months.rem_euclid(12) as u32 + 1;
            let next_total = total_months + 1;
            let ny = next_total.div_euclid(12);
            let nm = next_total.rem_euclid(12) as u32 + 1;
            let start = days_from_civil(y, m, 1) * 86_400_000;
            let end = days_from_civil(ny, nm, 1) * 86_400_000;
            (start, end, format!("{} {y}", month_name(m)))
        }
    }
}

pub fn run() {
    let app = application("TuneRust", App::update, App::view)
        .theme(|state: &App| state.palette().iced_theme(state.theme_mode))
        .subscription(App::subscription)
        .window_size(iced::Size::new(1280.0, 800.0));
    if let Err(error) = app.run_with(App::new) {
        eprintln!("TuneRust failed to start: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::{
        civil_from_days, current_lyric_index, days_from_civil, track_from_metadata, Page,
        SignalPalette, ThemeMode,
    };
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
        assert_eq!(Page::Recap.label(), "Recap");
    }

    #[test]
    fn synced_lyrics_highlight_the_latest_elapsed_line() {
        let lines = vec![
            json!({"time": 1.0, "text": "first"}),
            json!({"time": 4.5, "text": "second"}),
        ];

        assert_eq!(current_lyric_index(&lines, 4.4), Some(0));
        assert_eq!(current_lyric_index(&lines, 4.5), Some(1));
    }

    #[test]
    fn theme_modes_round_trip_and_differentiate_amoled() {
        assert_eq!(ThemeMode::from_str("amoled"), ThemeMode::Amoled);
        assert_eq!(ThemeMode::from_str("light"), ThemeMode::Light);
        assert_eq!(ThemeMode::from_str("unknown"), ThemeMode::Dark);
        assert_ne!(
            SignalPalette::for_mode(ThemeMode::Dark).surface,
            SignalPalette::for_mode(ThemeMode::Amoled).surface
        );
    }

    #[test]
    fn civil_date_round_trips_leap_years() {
        let days = days_from_civil(2024, 2, 29);
        assert_eq!(civil_from_days(days), (2024, 2, 29));
        let days = days_from_civil(2026, 12, 25);
        assert_eq!(civil_from_days(days), (2026, 12, 25));
    }
}
