# 🌸 TuneRust

> **A Rust-powered desktop music player with a familiar local-library and streaming interface.**

[![License: MIT](https://img.shields.io/badge/License-MIT-purple.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-blue.svg)]()
[![Rust](https://img.shields.io/badge/Rust-Tauri-DEA584.svg)](https://tauri.app/)
[![React](https://img.shields.io/badge/React-18-61DAFB.svg)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.7-3178C6.svg)](https://www.typescriptlang.org/)

---

## 🌟 Overview

TuneRust is the Rust-hosted continuation of ArchiveTune Desktop. It uses **Tauri 2** for the native desktop host and keeps the existing React interface while its Electron backend is being migrated to Rust.

The migration keeps the Material You interface and its renderer contracts while replacing the desktop host. The old Electron feature modules remain in `src/main` as reference code; they are not loaded by TuneRust.

### Rust migration status

The Rust host currently provides window controls, persistent favorites/playlists/preferences/listening history and podcast subscriptions, recursive local audio discovery with filename-based metadata, LRCLib lyrics lookup, SponsorBlock segment lookup, Apple Podcasts search and RSS feed parsing, and a built-in TuneRust Marketplace with native themes and UI extensions. The initial catalog is bundled and only supports reviewed TuneRust package IDs; it does not execute third-party JavaScript. YouTube Music lyrics fallback, playback/stream resolution, Spotify and YouTube Music accounts, AI translation, scrobbling, Discord presence, Together Mode, backups, and M3U import/export remain to be ported and return explicit not-implemented errors.

The interface remains React/TypeScript for feature continuity; this is a Rust desktop-backend migration, not a Rust rewrite of the renderer.

This repository addresses upstream ArchiveTune requests:
* **[#584: Linux version (flatpak/appimage)](https://github.com/rukamori/ArchiveTune/issues/584)**
* **[#900: Desktop/Web App - Archive Tune](https://github.com/rukamori/ArchiveTune/issues/900)**
* **[#1360: PC version of the app](https://github.com/rukamori/ArchiveTune/issues/1360)**

---

## 📦 Download (Windows & Linux)

TuneRust packaging is configured for Windows NSIS and Linux AppImage builds. Release downloads will be published from the TuneRust fork after feature parity work is complete.

---

## ✨ Features

The table below describes the inherited product scope; feature parity is still in progress (see the migration status above).

| Feature | Description |
|---|---|
| **🎨 Material You Dynamic Theming** | Full M3 dark, light, and AMOLED pure black themes with customizable seed accent color palettes. |
| **🧩 TuneRust Marketplace** | Built-in catalog of TuneRust-native themes and safe UI extensions; Spicetify packages are not directly compatible. |
| **🎵 YouTube Music Streaming** | Instant charts, search, and streaming via native InnerTube (`net.fetch`, VPN/proxy-aware) + `yt-dlp` fallback. |
| **💚 Spotify Connect Integration** | Import & play Spotify Liked Songs and all Playlists (with full pagination) resolved to high-fidelity audio streams. |
| **📁 Local Music Library** | Fast local directory scanning for MP3, FLAC, WAV, OGG, M4A, OPUS with ID3/tag parsing. |
| **🎤 Synced Waterfall Lyrics** | Synchronized line-by-line LRCLib + YouTube Music lyrics, click-to-seek, sync offset (-5s to +5s), Hide/Auto/Show controls, and **AI Lyrics Translation** (OpenAI / OpenRouter / Gemini). |
| **🎧 Podcasts & RSS** | Search Apple Podcasts directory or open custom RSS feeds, manage subscriptions, and stream episodes. |
| **👥 Together Mode (LAN Sync)** | Zero-dependency RFC 6455 WebSocket host & guest sync (`ws://<LAN-IP>:47820`) for shared playback over LAN/VPN. |
| **🎛️ Equalizer & Crossfade** | 5-band Graphic Equalizer (`60Hz–14kHz` + presets), `dynaudnorm` normalization, playback speed, and dual-audio crossfade. |
| **⏭️ SponsorBlock & Radio** | Automatic SponsorBlock segment skipping, Up Next Radio recommendations, and Albums/Artists/Playlists discovery tabs. |
| **❤️ Persistent Library & Backups** | Favorites, Custom Playlists with `.m3u` / `.m3u8` import/export, listening stats, and portable `.json` backup/restore. |
| **🎮 Desktop Integration** | Discord Rich Presence, hardware media keys (Windows SMTC / Linux MPRIS), System Tray controls, and Ambient Now Playing Canvas. |
| **📻 Scrobbling & Accounts** | Last.fm & ListenBrainz scrobbling plus Google/YouTube Music session sign-in (`SAPISIDHASH`). |
| **⏰ Sleep Timer & Offline Save** | Sleep timer (15m–60m / end-of-track), one-click track downloads, and dual `mpv` IPC + HTML5 Audio backend. |

---

## 🚀 Development Setup

### 1. Prerequisites

Install Node.js 20+, Rust via rustup, and the platform prerequisites required by [Tauri 2](https://tauri.app/start/prerequisites/). On Windows, install Visual Studio Build Tools with **Desktop development with C++**, the MSVC x64/x86 tools, and a Windows SDK; keep `cargo` and `rustc` on `PATH`.

### 2. Run Locally

```bash
npm install
npm run dev
```

### 3. Build & Package

```bash
npm run typecheck
npm run build        # Build the Tauri app for the current platform
```

---

## 🛠️ Architecture

```
archivetune-desktop/
├── src-tauri/                 # Rust/Tauri desktop host
├── src/
│   ├── main/                  # Legacy Electron backend reference (not loaded)
│   │   ├── index.ts           # Window lifecycle, tray, updates, IPC registration
│   │   ├── binaries.ts        # Cross-platform binary & system/VPN proxy resolver
│   │   ├── player.ts          # mpv IPC engine (UNIX sockets / Windows Named Pipes)
│   │   ├── ytmusic.ts         # InnerTube API (net.fetch, SAPISIDHASH) + yt-dlp fallback
│   │   ├── spotify.ts         # Spotify Web OAuth, full pagination & stream resolver
│   │   ├── library.ts         # Local music directory recursive scanner
│   │   ├── storage.ts         # Persistent favorites, playlists, M3U, stats & JSON backups
│   │   ├── lyrics.ts          # LRCLib + YouTube Music synced lyrics fetcher
│   │   ├── ai.ts              # AI lyrics translation (OpenAI / OpenRouter / Gemini)
│   │   ├── sponsorblock.ts    # SponsorBlock segment skipper
│   │   ├── scrobble.ts        # Last.fm & ListenBrainz scrobbling
│   │   ├── discord.ts         # Zero-dependency Discord Rich Presence IPC
│   │   ├── together.ts        # LAN Together Mode WebSocket host (RFC 6455)
│   │   ├── podcasts.ts        # Apple Podcasts search & RSS feed parser
│   │   └── preload.ts         # Secure contextBridge API for renderer
│   │
│   └── renderer/              # React + Vite interface
│       ├── components/        # TitleBar, Sidebar, MiniPlayer, NowPlayingOverlay, TrackRow
│       ├── pages/             # Home, Search, Spotify, Library, Podcasts, Settings
│       ├── store/             # Zustand player, UI, and library stores
│       ├── lib/               # usePlayer hook (mpv + HTML5 Audio fallback)
│       └── styles/            # globals.css with Material You CSS variables
│
├── .github/workflows/         # Automated Linux + Windows CI/CD build matrix
├── assets/                    # App icons & branding resources
├── package.json               # Frontend and Tauri CLI scripts
└── tsconfig.json              # TypeScript configuration
```

---

## 📄 License

Distributed under the MIT License. See `LICENSE` for more information.

## 💖 Acknowledgments

* [rukamori/ArchiveTune](https://github.com/rukamori/ArchiveTune) for the original Android design and inspiration.
* [mpv](https://mpv.io/) and [yt-dlp](https://github.com/yt-dlp/yt-dlp) for audio playback and media resolution.
