# TuneRust

> **A standalone desktop music player with a React/Vite interface and a Rust/Tauri backend.**

[![License: GPL-3.0-only](https://img.shields.io/badge/License-GPL--3.0--only-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-blue.svg)]()
[![Rust](https://img.shields.io/badge/Rust-Tauri-DEA584.svg)](https://tauri.app/)

---

## 🌟 Overview

TuneRust is a standalone application inspired by ArchiveTune Desktop. Its active interface is built with **React/Vite** and runs in a **Tauri 2** desktop shell, with application services and persistent storage implemented in Rust.

The old Electron main-process implementation remains in `src/main` as a migration reference; it is not loaded by TuneRust. The former Iced prototype in `src-tauri/src/iced_app.rs` is included only for tests; Iced is a Cargo dev-dependency and is not part of release builds. This is a Rust-backed desktop app with a React/Vite frontend, not a Rust-only UI.

### Current implementation status

The active React app provides the desktop shell, local library scanning and metadata, local playback through the WebView audio engine, favorites and playlists, a TuneRust-native Marketplace, LRCLIB lyrics, SponsorBlock lookup, podcasts/RSS, settings, and local monthly/yearly listening recaps. The Rust bridge includes public YouTube Music search, home/category feeds, collection lookup, radio suggestions, and stream resolution with a SHA-256-verified yt-dlp fallback. The fallback helper is downloaded for the current platform during `npm run dev` or `npm run build`, then bundled with the app. Recaps record listening events from this version onward; older aggregate play totals cannot be reconstructed into past periods.

YouTube Music account sign-in is not implemented; playback falls back to yt-dlp when anonymous InnerTube stream resolution is blocked. Last.fm login and scrobbling use the mobile-session flow: users sign in with their Last.fm username and password, while the app supplies its own API key and secret at build time. Release maintainers must configure `LASTFM_API_KEY` and `LASTFM_SECRET` as build environment variables (or GitHub Actions secrets); users do not enter API credentials. Spotify Web Player login, saved tracks, playlists, and YouTube Music track matching are connected to the Rust bridge. Discord Rich Presence is implemented but requires a TuneRust Discord Application ID at build time. Spotify account statistics, AI translation, Together Mode, backups, and M3U import/export are not connected to the Rust bridge. Feature parity with ArchiveTune Desktop is incomplete.

This repository addresses upstream ArchiveTune requests:
* **[#584: Linux version (flatpak/appimage)](https://github.com/rukamori/ArchiveTune/issues/584)**
* **[#900: Desktop/Web App - Archive Tune](https://github.com/rukamori/ArchiveTune/issues/900)**
* **[#1360: PC version of the app](https://github.com/rukamori/ArchiveTune/issues/1360)**

---

## Download (Windows & Linux)

Releases use Tauri packaging for Windows NSIS and Linux AppImage.
Each release includes its GPL-3.0 license and MIT notices; GitHub also provides source archives for the exact release tag.

## Features

| Area | Status |
|---|---|
| React/Vite desktop interface with cyber/technical styling | Active |
| Local music library, metadata, playback, favorites, and playlists | Available |
| Local listening history and monthly/yearly recaps | Available; history begins with this implementation |
| Lyrics, SponsorBlock lookup, podcasts/RSS, and TuneRust Marketplace | Rust bridge available |
| YouTube Music search, feeds, collections, and radio suggestions | Rust bridge implemented; needs live-service verification |
| YouTube Music streaming | Direct resolution plus bundled yt-dlp fallback |
| YouTube Music account sign-in | Rust port pending |
| Spotify login, Liked Songs, playlists, and track matching | Web Player/manual credentials via an undocumented Spotify GraphQL API |
| Last.fm login and scrobbling | Rust bridge implemented; requires build-time app credentials |
| Last.fm account statistics | Rust port pending |
| Discord Rich Presence | Rust bridge implemented; requires a build-time Discord Application ID and Discord desktop client |
| AI translation, Together Mode, M3U, and backups | Rust port pending |

### Spotify connection

The current connection flow opens Spotify Web Player for sign-in and uses the resulting session to read Liked Songs and playlists through Spotify's undocumented internal GraphQL API. It does not require a Spotify Developer Client ID. A manual option accepts an access token or `sp_dc` session cookie; treat these as credentials and never share them. Spotify can change or restrict these private endpoints, and their use may be subject to Spotify's terms. TuneRust resolves selected tracks through YouTube Music; it does not stream audio from Spotify.

### Discord Rich Presence

Discord Rich Presence shows the current track and playback progress while music is playing, and clears when playback is paused or the setting is off. To enable it in a build, configure the public `DISCORD_CLIENT_ID` from a Discord Application you own as a build environment variable (or a GitHub Actions repository variable). No bot token or client secret is needed. If the variable is missing, the setting remains unavailable in that build.

TuneRust checks the latest release in `nevemneznamhehe/TunerRust` at startup and from **Settings → Check Updates**, then links to that GitHub release. This is a release notification, not an automatic download or installer: users must download and install the release themselves.

---

## 🚀 Development Setup

### 1. Prerequisites

Install Node.js LTS, Rust via rustup, and the platform prerequisites for Tauri. On Windows, install Visual Studio Build Tools with **Desktop development with C++**, the MSVC tools, and a Windows SDK. On Linux, install the WebKitGTK and ALSA development packages.

The first `npm run dev` or `npm run build` downloads the pinned yt-dlp release for the current platform and verifies it against the release's SHA-256 manifest before packaging.

### Run Locally

```sh
npm ci
npm run dev
```

### Test and Build

```sh
cargo test --manifest-path src-tauri\Cargo.toml
npm run typecheck
npm run build
```

---

## 🛠️ Architecture

```
TunerRust/
├── src-tauri/                 # Rust/Tauri app shell, bridge, storage, and services
├── src/
│   ├── main/                  # Legacy Electron service reference (not loaded)
│   └── renderer/              # Active React/Vite interface
│       ├── components/        # Desktop shell, navigation, player, and track UI
│       ├── pages/             # Home, Search, Spotify, Recap, Library, Podcasts, Settings
│       ├── store/             # Zustand player, UI, and library stores
│       ├── lib/               # Tauri bridge and player integration
│       └── styles/            # Signal palette and desktop styling
│
├── .github/workflows/         # Automated Linux + Windows CI/CD build matrix
├── assets/                    # App icons & branding resources
├── package.json               # Legacy frontend and Tauri tooling
└── tsconfig.json              # TypeScript configuration
```

---

## 📄 License

TuneRust is distributed under the GNU General Public License v3.0 only (`GPL-3.0-only`); see `LICENSE`. The original MIT license notice is retained in `LICENSE-MIT` for MIT-licensed portions and their required notices. Third-party dependencies and bundled tools remain under their respective licenses; consult their notices and license files. GitHub release pages provide the source archive matching each binary release.

## 💖 Acknowledgments

* [rukamori/ArchiveTune](https://github.com/rukamori/ArchiveTune) for the original Android design and inspiration.
* TuneRust's Spotify GraphQL operations and persisted-query hashes are adapted from ArchiveTune's [GPL-3.0-licensed `spotifycore`](https://github.com/rukamori/ArchiveTune/tree/2973fbbeb805235d159dc7e2f54c04827f8eed49/spotifycore).
* [mpv](https://mpv.io/) and [yt-dlp](https://github.com/yt-dlp/yt-dlp) for audio playback and media resolution.
