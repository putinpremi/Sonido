<div align="center">

# Sonido

**A native Rust + Tauri v2 + Svelte desktop music player with an Apple Liquid Glass UI, YouTube Music & Spotify integration, offline repeat-listen Downloads, 64-bit parametric AutoEQ DSP, multi-provider word-synced lyrics with transliteration, Cinema Stage, and Discord Rich Presence.**

[![Status](https://img.shields.io/badge/Status-Beta%20%2F%20Under%20Development-yellow?style=flat-square)](#)
[![PRs Closed](https://img.shields.io/badge/Pull%20Requests-Closed%20During%20Beta-red?style=flat-square)](#)
[![Rust](https://img.shields.io/badge/Backend-Rust-orange?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Shell-Tauri%20v2-24C8D8?style=flat-square&logo=tauri)](https://v2.tauri.app/)
[![Svelte 5](https://img.shields.io/badge/Frontend-Svelte%205%20%2B%20TS-FF3E00?style=flat-square&logo=svelte)](https://svelte.dev/)

</div>

---

> **Project Renamed: Echo → Sonido**
>
> **Echo** was the old name of this project — the new name going forward is **Sonido**. Most old `Echo` references across the codebase and UI have been removed; if you spot any remaining old references, please report them in **Issues**.

> **Beta Notice — Pull Requests Closed**
>
> Sonido is currently in **beta** and under active development. Features, internal APIs, and the UI are evolving rapidly — **please do not open any Pull Requests while the project is in Beta**.
>
> **Architecture:** Sonido will **continue on Rust + Tauri v2 + Svelte 5 (TypeScript)**. All audio decoding, 64-bit biquad EQ DSP, real-time FFT analysis, HTTP range streaming, smart downloads, Discord IPC, lyrics synchronization, and transliteration run natively in **Rust**, powering the frosted **Apple Liquid Glass** Svelte desktop interface.

---

## Features

### Apple Liquid Glass UI & Desktop Shell (`Svelte 5 + TypeScript`)
- **Dark & Light Glass Modes** — Smoked obsidian dark glass and pearlescent light glass with live header theme switching, GPU-isolated blurred album-art backdrop, floating bottom pill dock, and collapsible minimal icon sidebar.
- **Low-End Smooth Mode** — Optional toggle in Settings that disables heavy `backdrop-filter` blurs and caps visualizer updates to conserve GPU/CPU on older hardware without touching audio quality.
- **Dedicated Desktop Views** — `Home` (Speed dial songs, **Recommended for your taste** with live Refresh, Jump back in playlists, and blended Song mixes), `Discover` (click-to-play rows + `⋯` action menu with *Play Now*, *Play Next*, *Add to Queue*, and *Download for Offline*), `Now Playing` (with interactive waveform scrubber & spectrum), `Queue & Library` (`Active Queue`, `YouTube Music`, `Spotify`, and `Downloaded`), `Synced Lyrics`, and `Settings`.
- **Topbar Downloads Shortcut** — Dedicated **Downloads** pill in the header jumping straight to your saved offline songs.

### Connected Accounts (`YouTube Music` & `Spotify`)
- **YouTube Music Integration** — Built-in WebView sign-in or cookie import (encrypted at rest via Windows DPAPI) syncing library playlists, likes, home recommendations, and radio-seeded taste mixes.
- **Spotify Integration** — Connect via embedded Spotify Web session, `sp_dc` cookie, optional OAuth 2.0 PKCE, or paste any Spotify playlist/album/track link directly with per-track `oembed` artwork backfill and unified search switching (`All` / `YTM` / `Spotify`).

### Audio Engine & Honest Codec Reporting (`Rust`)
- **Multi-Format Native Decoding** — Pure-Rust decoding via `symphonia` supporting `MP3`, `FLAC`, `OGG / Vorbis`, `AAC`, `M4A / ISOMP4`, `WAV`, `PCM`, and `ALAC`.
- **64-Bit Real-Time AutoEQ & Parametric DSP** (`audio/dsp.rs`) — Double-precision biquad filters (`PK`, `LSC`, `HSC`), auto headroom preamp compensation, 10-band rack, target presets, and EqualizerAPO / AutoEQ `.txt` import.
- **Honest Audio Quality Badge** — Reads real stream/container metadata from the active decoder (`AAC · 44.1 kHz (YouTube Stream · Lossy)`, `MP3 · 44.1 kHz (Lossy)`, or true `FLAC · 24-bit / 96.0 kHz (Lossless Hi-Res)`).
- **Low-Latency Output & Device Switching** — Cross-platform playback over `cpal` + lock-free `ringbuf` with runtime output device switching.
- **60Hz Real-Time FFT Analysis** — 1024-point Hann-windowed `rustfft` computing `sub_bass`, `bass`, `mid`, `high`, `energy`, beat onset detection, and a 32-band spectrum streamed over Tauri IPC channels.
- **OS Media Key Integration** — Hardware play/pause/next/previous controls and lockscreen metadata via `souvlaki`.
- **Local Library & Drag-and-Drop** — Import individual audio files, recursively scan folders (`walkdir`), or drag-and-drop tracks with tag & cover art extraction (`lofty`).

### Streaming, Smart Downloads & Offline Playback
- **Music Search & Discovery** — Track search backed by YouTube Music InnerTube, Spotify catalog, and iTunes metadata fallback (`src-tauri/src/sources/search.rs`).
- **Progressive HTTP Range Streaming with 403 Recovery** (`puller.rs` + `cache.rs`) — Resolves direct audio streams via InnerTube (`VISIONOS` + `visitorData` auto-refresh, 1 MiB `IOS` guard, alternate match fallback, and Piped fallback) with sequential 512 KB HTTP `Range` streaming and automatic mid-stream 403 URL recovery.
- **Smart Repeat-Listen Downloads & Offline Mode** — Songs stream smoothly via temporary `.part` staging and automatically save to **Downloads** once you listen ≥30s across **3 plays** by default (or immediately when clicking **Download** / **Download Playlist**). Downloaded YouTube Music and Spotify tracks store full metadata & aliases in `index.json` so they play **100% offline**.
- **Configurable Limits & Least-Heard Eviction** — Pick storage limit (`500 MB`–`5 GB` or custom `MB`/`GB`) and auto-save play count (`2`, `3`, `5`, or custom) in Settings; when storage is full, the least-heard tracks are automatically uncached first.

### Multi-Provider Word Lyrics, Transliteration & Cinema Stage
- **On-Demand Lyrics Provider Dropdown** — Pick `Auto (Best Sync)`, `Apple TTML` (`BetterLyrics`), `LyricsPlus`, `NetEase` (`YRC`), `LRCLIB`, or `YouTube` directly from **Synced Lyrics** or the **Floating Lyrics** menu:
  - **BetterLyrics (Apple Music TTML)** pure-Rust `<p>` / `<span>` syllable parser
  - **LyricsPlus** (`Apple` & `Musixmatch` word sync)
  - **NetEase Cloud Music** multi-candidate ranking across `YRC`, `KRC`, and `LRC`
  - **LRCLIB**, local `.lrc` sidecar files, embedded file lyrics tags, and YouTube Music plain lyrics fallback
- **Lyrics Transliteration (`Romanize`)** (`sources/translit.rs`) — Defaults to **Original** script with a one-click **Romanize** toggle across **Synced Lyrics**, **Now Playing**, and **Cinema Stage**. Runs offline phonetic converters for Korean Hangul, Japanese Kana, Hindi Devanagari, Cyrillic, and Arabic, plus context-aware Japanese Kanji / Chinese Hanzi romanization aligned to word-sync timestamps and cached for offline replays.
- **In-App Synced Lyrics & Floating Overlay** (`lyrics.html`) — Word-level sweep highlighting, click-any-line seek, live timing offset (`-0.25s` / `+0.25s`), refresh, persistent disk cache, and an always-on-top mini overlay with click-through lock.
- **Fullscreen Cinema Stage** (`CinemaStage.svelte`) — Beat-reactive stage themes (`Constellation`, `Editorial`, and iOS-style `Messages`) with optional lockscreen clock and OLED black backdrop.

### Discord Rich Presence (`Rust` IPC)
- **Native Zero-Dependency Discord IPC** (`discord_rpc.rs`) — Connects directly to the local Discord desktop pipe showing **Listening to Sonido** with **Idling** presence on launch/stop, song title, artist, synced start/end progress bar, track artwork, and YouTube Music / Spotify listen links, with toggles (`Progress Bar`, `Hide When Paused`, `Song Link Button`) in Settings.

### Screen Edge Glow & Adaptive Palette
- **Album Art Color Extraction** — Extracts palette hex colors from active cover art (`visuals/colors.rs`).
- **Perimeter Edge Glow Overlay** (`glow.html`) — Transparent always-on-top click-through screen glow with customizable rim size, bloom blur, intensity, reactive modes (`Audio`, `Orbit`, `Spectrum`, `Breathe`), auto album or custom 2-color palettes, and multi-monitor targeting.

---

## Roadmap

- [x] **Real-Time AutoEQ & Parametric DSP** — 64-bit Rust biquad PEQ/shelf filters, auto headroom preamp, 10-band rack, target presets, and EqualizerAPO/AutoEQ `.txt` import.
- [x] **YouTube Music & Spotify Account Sync + Unified Home** — Secure DPAPI-encrypted account sessions, link import, speed dial, and taste-seeded mixes.
- [x] **Offline Downloads Library & Smart Eviction** — Repeat-listen auto-downloading, configurable storage/play limits, least-heard eviction, and offline Spotify + YTM playback.
- [x] **Discord Rich Presence & Lyrics Transliteration** — Native Discord IPC status and Original/Romanized word-synced lyrics.
- [ ] **Lossless Audio Streaming Integration** — Add true lossless stream resolution alongside honest bitrate/codec telemetry.
- [ ] **Persistent Custom Playlists & SQLite Library** — User-created local playlists and fast SQLite library indexing.
- [ ] **Shortcuts & Signed Release Installers** — Customizable global/in-app keyboard shortcuts and signed installers across Windows (`MSI` / `NSIS`), macOS, and Linux.

---

## Project Structure

```text
Sonido/
├── .github/workflows/
│   └── release.yml               # Automated Windows .exe build & GitHub Release workflow
├── index.html                    # Main player window entry
├── glow.html                     # Transparent ambient edge-glow overlay window
├── lyrics.html                   # Floating desktop synced-lyrics overlay window
├── package.json                  # Frontend scripts & Tauri v2 / Svelte 5 dependencies
├── src/                          # Svelte 5 + TypeScript frontend
│   ├── App.svelte                # Shell, navigation, discovery menu, lyrics & dock
│   ├── app.css                   # Apple Liquid Glass dark/light & low-end CSS tokens
│   ├── lib/
│   │   ├── components/
│   │   │   ├── HomeView.svelte       # Speed dial, taste recommendations & playlists
│   │   │   ├── NowPlayingView.svelte # Stage view with waveform scrubber & spectrum
│   │   │   ├── QueueView.svelte      # Active Queue, YTM, Spotify & Downloaded tabs
│   │   │   ├── SettingsView.svelte   # Audio devices, AutoEQ, Accounts, Downloads & Discord RPC
│   │   │   ├── ProviderLogo.svelte   # YouTube Music & Spotify vector icons
│   │   │   └── CinemaStage.svelte    # Constellation, Editorial & Messages fullscreen stage
│   │   ├── lyricsSync.ts         # Word/line sweep interpolation helpers
│   │   ├── playerApi.ts          # Tauri command & IPC channel wrappers
│   │   └── types.ts              # Shared TypeScript interfaces
│   └── windows/
│       ├── glow/glow.ts          # Perimeter glow canvas renderer
│       └── lyrics/lyrics.ts      # Desktop overlay lyrics renderer
└── src-tauri/                    # Native Rust + Tauri v2 backend
    ├── Cargo.toml
    ├── tauri.conf.json
    └── src/
        ├── lib.rs                # AppState, IPC commands & multi-window lifecycle
        ├── models.rs             # Serializable track, playback, downloads & lyrics models
        ├── discord_rpc.rs        # Pure-Rust Discord IPC Rich Presence manager
        ├── media_controls.rs     # OS media key integration (souvlaki)
        ├── metadata.rs           # Local file/folder scanning & tag parsing (lofty)
        ├── audio/
        │   ├── dsp.rs            # 64-bit Rust biquad EQ DSP & AutoEQ .txt parser
        │   ├── engine.rs         # Symphonia decoder + codec quality telemetry + cpal output
        │   └── fft.rs            # 1024-pt Hann FFT & beat/band analyzer
        ├── sources/
        │   ├── accounts.rs       # YTM & Spotify auth, playlist sync & taste recommendations
        │   ├── search.rs         # YouTube Music InnerTube & iTunes search
        │   ├── puller.rs         # Audio stream URL resolution + visitorData/403 fallback
        │   ├── cache.rs          # Sequential Range streaming, repeat-listen Downloads & least-heard eviction
        │   ├── lyrics.rs         # Multi-provider lyrics resolver (TTML, LyricsPlus, NetEase, LRCLIB, YTM)
        │   └── translit.rs       # Offline phonetic & CJK lyrics transliteration engine
        └── visuals/
            ├── colors.rs         # Artwork palette extractor
            ├── glow_window.rs    # Always-on-top monitor glow overlay manager
            └── lyrics_window.rs  # Floating lyrics window manager
```

---

## Running Locally

### Prerequisites
- [Rust](https://www.rust-lang.org/tools/install) (stable toolchain)
- [Node.js](https://nodejs.org/) (v20+ recommended)
- [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (on Windows: Microsoft Edge WebView2 & MSVC build tools)

### Development Setup

```powershell
# 1. Install frontend dependencies
npm install

# 2. Launch Sonido in development mode
npm run tauri dev
```

### Checks, Tests & Release Build

```powershell
# Frontend typecheck
npm run check

# Rust unit tests
cargo test --offline --manifest-path src-tauri/Cargo.toml

# Standalone Windows .exe & installer bundle
npm run tauri build
```

Pushing to `main` (or pushing a `v*` tag) also triggers [release.yml](.github/workflows/release.yml) on GitHub Actions to run checks, execute tests, build the Windows `.exe` / installers, create an incremental tag, and publish a GitHub Release automatically.

---

<div align="center">

## 🎖️ Special Thanks

# [theogshinigami](https://github.com/theogshinigami)

**UI & Feature Auditor**

*Theogshinigami — UI/UX critic, feature shaper, and the reason Sonido looks and feels as good as it does.*
*The backbone of Sonido's visual quality.*

[![theogshinigami](https://img.shields.io/badge/UI%20%26%20Feature%20Auditor-theogshinigami-blueviolet?style=for-the-badge&logo=github)](https://github.com/theogshinigami)

</div>

---

<div align="center">
<sub>Built with Rust &bull; Tauri v2 &bull; Svelte 5 (Beta — PRs Closed)</sub>
</div>
