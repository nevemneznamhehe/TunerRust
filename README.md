# TuneRust

> **A standalone desktop music player with a React/Vite interface and a Rust/Tauri backend.**

[![License: MIT](https://img.shields.io/badge/License-MIT-purple.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-blue.svg)]()
[![Rust](https://img.shields.io/badge/Rust-Tauri-DEA584.svg)](https://tauri.app/)

---

## 🌟 Overview

TuneRust is a standalone application inspired by ArchiveTune Desktop. Its active interface is built with **React/Vite** and runs in a **Tauri 2** desktop shell, with application services and persistent storage implemented in Rust.

The old Electron main-process implementation remains in `src/main` as a migration reference; it is not loaded by TuneRust. The former Iced prototype is kept test-only. This is a Rust-backed desktop app with a web frontend, not a Rust-only UI.

### Current implementation status

The active React app provides the desktop shell, local library scanning and metadata, local playback through the WebView audio engine, favorites and playlists, a TuneRust-native Marketplace, LRCLIB lyrics, SponsorBlock lookup, podcasts/RSS, settings, and local monthly/yearly listening recaps. The Rust bridge includes public YouTube Music search, home/category feeds, collection lookup, radio suggestions, and stream resolution with a SHA-256-verified yt-dlp fallback. The fallback helper is downloaded for the current platform during `npm run dev` or `npm run build`, then bundled with the app. Recaps record listening events from this version onward; older aggregate play totals cannot be reconstructed into past periods.

YouTube Music account sign-in is not implemented; playback falls back to yt-dlp when anonymous InnerTube stream resolution is blocked. Last.fm login and scrobbling use the mobile-session flow: users sign in with their Last.fm username and password, while the app supplies its own API key and secret at build time. Release maintainers must configure `LASTFM_API_KEY` and `LASTFM_SECRET` as build environment variables (or GitHub Actions secrets); users do not enter API credentials. Spotify login, saved tracks, playlists, and YouTube Music track matching are connected to the Rust bridge. Spotify Web Login needs a TuneRust Spotify Developer app Client ID; Spotify account statistics, AI translation, Discord presence, Together Mode, backups, and M3U import/export are not connected to the Rust bridge. Feature parity with ArchiveTune Desktop is incomplete.

This repository addresses upstream ArchiveTune requests:
* **[#584: Linux version (flatpak/appimage)](https://github.com/rukamori/ArchiveTune/issues/584)**
* **[#900: Desktop/Web App - Archive Tune](https://github.com/rukamori/ArchiveTune/issues/900)**
* **[#1360: PC version of the app](https://github.com/rukamori/ArchiveTune/issues/1360)**

---

## Download (Windows & Linux)

Releases use Tauri packaging for Windows NSIS and Linux AppImage.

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
| Spotify login, Liked Songs, playlists, and track matching | Rust bridge implemented; Web Login needs app Client ID |
| Last.fm login and scrobbling | Rust bridge implemented; requires build-time app credentials |
| Last.fm account statistics | Rust port pending |
| AI translation, Discord presence, Together Mode, M3U, and backups | Rust port pending |

### Spotify sign-in and release checks

Configure `SPOTIFY_CLIENT_ID` at build time to enable Secure Web Login. Register this exact redirect URI in the Spotify Developer app:

```text
http://127.0.0.1:43857/callback
```

For GitHub Actions builds, add `SPOTIFY_CLIENT_ID` as a repository **variable**. For a local build, set it in the build environment before running `npm run build`. Without it, the Spotify page explains that Web Login is unavailable; connecting with a Spotify access token or `sp_dc` cookie remains available as a manual fallback. TuneRust reads Spotify Liked Songs and playlists and resolves selected tracks through YouTube Music; it does not stream audio from Spotify.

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

Distributed under the MIT License. See `LICENSE` for more information.

## 💖 Acknowledgments

* [rukamori/ArchiveTune](https://github.com/rukamori/ArchiveTune) for the original Android design and inspiration.
* [mpv](https://mpv.io/) and [yt-dlp](https://github.com/yt-dlp/yt-dlp) for audio playback and media resolution.
