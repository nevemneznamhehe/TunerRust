# TuneRust

> **A standalone desktop music player inspired by ArchiveTune — transitioning from React/TypeScript + Rust (1.2.4) to a fully native Rust + Iced app (1.3).**

[![License: GPL-3.0-only](https://img.shields.io/badge/License-GPL--3.0--only-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-blue.svg)]()
[![Rust](https://img.shields.io/badge/Rust-Tauri%20%E2%86%92%20Iced-DEA584.svg)](https://iced.rs/)

---

## 🌟 Overview

TuneRust is a standalone desktop music player inspired by ArchiveTune Desktop. The repository is currently mid-transition between two generations:

| Release Line | Stack | Status |
|---|---|---|
| **1.2.4** | **TypeScript / React / Vite** UI inside **Tauri 2**, with Rust backend services | Released (`v1.2.4`) |
| **1.3** | **Fully native Rust** UI with **Iced 0.13** + **rodio** audio engine (no WebView / Node runtime) | In active development (`src-tauri/src/iced_app.rs`) |

The legacy Electron main-process implementation remains in `src/main` as a migration reference and is not loaded by TuneRust. The new native Iced frontend lives in `src-tauri/src/iced_app.rs` (currently compiled under `#[cfg(test)]` until cut over to the release binary for 1.3).

### Current implementation status

**1.2.4 (React/TypeScript + Rust/Tauri)** provides the desktop shell, local library scanning and metadata, local playback through the WebView audio engine, favorites and playlists, a TuneRust-native Marketplace, LRCLIB lyrics, SponsorBlock lookup, podcasts/RSS, settings, and local monthly/yearly listening recaps. Its Rust bridge includes public YouTube Music search, home/category feeds, collection lookup, radio suggestions, and stream resolution with a SHA-256-verified yt-dlp fallback (downloaded during `npm run dev` or `npm run build` and bundled with the app).

**1.3 (Rust + Iced, in progress)** mirrors the TuneRust signal palette (Signal Dark, AMOLED Black, Clean Light), sidebar + equalizer footer, MiniPlayer, full Now Playing overlay with synced LRCLIB lyrics, async cover-art loading, queue/prev/next controls, live YouTube Music feeds & search, collection drill-down, Recap, full playlist CRUD, Podcasts, Marketplace, Last.fm login/Now Playing, Discord Rich Presence, and update checks. Remaining items before the 1.3 release include switching the binary entrypoint off Tauri, HTTP audio streaming into `rodio` (for YouTube Music and podcasts), and native Spotify OAuth.

YouTube Music account sign-in is not implemented; in 1.2.4 playback falls back to yt-dlp when anonymous InnerTube stream resolution is blocked. Last.fm login and scrobbling use the mobile-session flow: users sign in with their Last.fm username and password, while the app supplies its own API key and secret at build time (`LASTFM_API_KEY` and `LASTFM_SECRET`). Spotify Web Player login, saved tracks, playlists, and YouTube Music track matching are connected to the Rust bridge in 1.2.4. Discord Rich Presence maintains a persistent IPC connection and accepts `DISCORD_CLIENT_ID` at build time or runtime. Spotify account statistics, AI translation, Together Mode, backups, and M3U import/export are not yet ported to Rust.

This repository addresses upstream ArchiveTune requests:
* **[#584: Linux version (flatpak/appimage)](https://github.com/rukamori/ArchiveTune/issues/584)**
* **[#900: Desktop/Web App - Archive Tune](https://github.com/rukamori/ArchiveTune/issues/900)**
* **[#1360: PC version of the app](https://github.com/rukamori/ArchiveTune/issues/1360)**

---

## Download (Windows & Linux)

**1.2.4** releases use Tauri packaging for Windows NSIS and Linux AppImage. **1.3** will replace Tauri packaging with native Rust/Iced binaries (Windows NSIS & Linux AppImage). GitHub provides source archives for each release tag.

## Features

| Area | 1.2.4 (React/TS + Rust) | 1.3 (Rust + Iced) |
|---|---|---|
| Desktop UI & theming (Signal Dark / AMOLED / Light) | Active (React/Vite + Tailwind) | Rebuilt in `iced_app.rs` (test-gated) |
| Local music library, metadata, favorites & playlists | Available | Available (with full playlist CRUD) |
| Local audio playback & queue | WebView audio engine | `rodio` engine with queue, prev/next & auto-advance |
| Local listening history & monthly/yearly recaps | Available | Available |
| Synced LRCLIB lyrics & Now Playing overlay | Available | Available (click-to-seek) |
| SponsorBlock lookup, podcasts/RSS & Marketplace | Available | Wired (podcast audio streaming pending) |
| YouTube Music search, feeds & collections | Available | Wired (live feeds, charts & drill-down) |
| YouTube Music audio streaming | Direct + bundled `yt-dlp` fallback | Pending HTTP streaming into `rodio` |
| YouTube Music account sign-in | Pending | Pending |
| Spotify login, Liked Songs, playlists & matching | Web Player / manual `sp_dc` | Session status only (native OAuth pending) |
| Last.fm login & scrobbling | Available (build-time credentials) | Login/logout & Now Playing wired |
| Discord Rich Presence | Persistent IPC (build/runtime `DISCORD_CLIENT_ID`) | Persistent IPC (build/runtime `DISCORD_CLIENT_ID`) |
| AI translation, Together Mode, M3U & backups | Pending | Pending |

### Spotify connection

The current connection flow opens Spotify Web Player for sign-in and uses the resulting session to read Liked Songs and playlists through Spotify's undocumented internal GraphQL API. It does not require a Spotify Developer Client ID. A manual option accepts an access token or `sp_dc` session cookie; treat these as credentials and never share them. Spotify can change or restrict these private endpoints, and their use may be subject to Spotify's terms. TuneRust resolves selected tracks through YouTube Music; it does not stream audio from Spotify.

### Discord Rich Presence

Discord Rich Presence maintains a persistent local IPC connection to show the current track and playback progress (including seeks) while music is playing, clears when playback is paused or disabled, and closes cleanly on exit. Configure the public `DISCORD_CLIENT_ID` from a Discord Application you own as a build environment variable (GitHub Actions repository variable) **or** as a runtime environment variable. No bot token or client secret is needed. If the variable is missing, the setting remains unavailable.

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
├── src-tauri/
│   ├── src/
│   │   ├── iced_app.rs        # 1.3 native Rust + Iced 0.13 UI (Signal Dark/AMOLED/Light)
│   │   ├── lib.rs             # 1.2.4 Tauri IPC bridge & app lifecycle
│   │   ├── discord.rs         # Persistent Discord Rich Presence IPC client
│   │   ├── lastfm.rs          # Last.fm mobile-session auth & scrobbling
│   │   ├── spotify.rs         # Spotify Web Player / GraphQL integration
│   │   ├── ytmusic.rs         # YouTube Music InnerTube & yt-dlp resolver
│   │   ├── library.rs         # Local audio scanner & metadata (lofty)
│   │   ├── lyrics.rs          # LRCLIB synced lyrics lookup
│   │   ├── podcasts.rs        # Apple Podcasts search & RSS parser
│   │   ├── sponsorblock.rs    # SponsorBlock segment lookup
│   │   ├── marketplace.rs     # Native TuneRust themes & extensions catalog
│   │   ├── storage.rs         # Persistent JSON store & recap aggregation
│   │   └── updates.rs         # GitHub release update checker
│   └── Cargo.toml             # Rust dependencies (Tauri for 1.2.4, Iced + rodio for 1.3)
├── src/
│   ├── main/                  # Legacy Electron service reference (not loaded)
│   └── renderer/              # 1.2.4 React/Vite/TypeScript interface
│       ├── components/        # Desktop shell, navigation, player, and track UI
│       ├── pages/             # Home, Search, Spotify, Recap, Library, Podcasts, Settings
│       ├── store/             # Zustand player, UI, and library stores
│       ├── lib/               # Tauri bridge and player integration
│       └── styles/            # Signal palette and desktop styling
│
├── .github/workflows/         # Automated Linux + Windows CI/CD build matrix
├── assets/                    # App icons & branding resources
├── package.json               # 1.2.4 frontend and Tauri tooling
└── tsconfig.json              # TypeScript configuration
```

---

## 📄 License

TuneRust is distributed under the GNU General Public License v3.0 only (`GPL-3.0-only`); see `LICENSE`. The original MIT license notice is retained in `LICENSE-MIT` for MIT-licensed portions and their required notices. Third-party dependencies and bundled tools remain under their respective licenses; consult their notices and license files. GitHub release pages provide the source archive matching each binary release.

## 💖 Acknowledgments

* [rukamori/ArchiveTune](https://github.com/rukamori/ArchiveTune) for the original Android design and inspiration.
* TuneRust's Spotify GraphQL operations and persisted-query hashes are adapted from ArchiveTune's [GPL-3.0-licensed `spotifycore`](https://github.com/rukamori/ArchiveTune/tree/2973fbbeb805235d159dc7e2f54c04827f8eed49/spotifycore).
* [mpv](https://mpv.io/) and [yt-dlp](https://github.com/yt-dlp/yt-dlp) for audio playback and media resolution.
