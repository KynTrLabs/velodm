<div align="center">

# ⚡ VeloDM

**High-Performance, Open-Source Multi-Segment Download Manager for Windows**

*A modern, lightweight, ad-free alternative to IDM, Free Download Manager (FDM), and JDownloader — powered by Rust, Tokio, Tauri v2, and React 19.*

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8D8?logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.7-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-10B981.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6?logo=windows&logoColor=white)](#quick-start--build-from-source)

**English** | [Türkçe](README.tr.md)

</div>

---

## Why VeloDM?

Most desktop download managers force a trade-off: **IDM** is fast but closed-source and paid; **JDownloader** is powerful but heavy on Java/RAM and bundled with adware; **Electron-based managers** consume hundreds of megabytes of memory just to sit in your tray.

**VeloDM** combines an asynchronous **Rust + Tokio** multi-segment HTTP download engine with a crisp **Tauri v2 + React** dark-mode UI — delivering blazing-fast parallel downloads, YouTube/HLS/DASH media extraction, and seamless browser integration with minimal CPU and memory overhead.

| Feature | VeloDM | IDM | FDM | JDownloader 2 |
| --- | :---: | :---: | :---: | :---: |
| Free & Open Source (MIT) | ✅ | ❌ (Paid) | ❌ (Closed) | ⚠️ (Ad-supported) |
| Multi-Segment Acceleration (up to 16x) | ✅ | ✅ | ✅ | ✅ |
| IDM-Style Per-Segment Progress & Speed Graph | ✅ | ✅ | ⚠️ | ❌ |
| Built-in YouTube / Playlist / HLS / DASH (`yt-dlp` + `ffmpeg`) | ✅ | ⚠️ (Basic) | ⚠️ (Add-on) | ✅ |
| Native Messaging Browser Extensions (Chrome & Firefox/Zen) | ✅ | ✅ | ✅ | ⚠️ |
| Expired Link Refresh (Resume from Exact Byte) | ✅ | ✅ | ❌ | ⚠️ |
| Lightweight Native Runtime (Rust + WebView2, No Electron/JVM) | ✅ | ✅ | ✅ | ❌ |
| Built-in Bilingual UI (English & Turkish) | ✅ | ✅ | ✅ | ✅ |

---

## Key Features

- **🚀 Multi-Segment Download Engine (1–16 Connections)**: Splits files using HTTP `Range` requests with automatic single-connection fallback, atomic disk writes, pause/resume across restarts, and SQLite state persistence.
- **📊 Live Segment Visualizer & Speed Sparkline**: Inspect every segment's live percentage in an IDM-style segmented bar alongside a real-time 60-sample SVG speed graph.
- **🎬 Built-in Media & Stream Downloader (`yt-dlp` + `ffmpeg`)**: Download YouTube videos, full playlists with selective checkboxes, HLS (`.m3u8`), and DASH (`.mpd`) streams in 4K/1080p/720p MP4 or MP3/M4A with optional `.srt` or embedded subtitles and one-click Quick Download profiles.
- **🌐 Chrome, Edge, Brave, Firefox & Zen Browser Extensions**: Intercepts browser downloads, detects streaming media on the page, forwards session headers (`Cookie`, `Referer`, `User-Agent`), and wakes up VeloDM cleanly via a Rust **Native Messaging Host** (`velodm-native-host.exe`) with token-authenticated localhost HTTP fallback.
- **🔄 Expired URL Refresh**: Swap an expired download link (with updated `Referer` / `Cookie`) and verify file size to resume from the exact downloaded byte without losing progress.
- **⏱️ Queue, Scheduler & Bandwidth Limiter**: Set max concurrent downloads, schedule automatic start/stop time windows, throttle global or per-task speeds with a token-bucket limiter, and trigger Sleep or Shutdown upon completion.
- **📋 Smart Automation**: Automatic category subfolders (`Videos`, `Music`, `Archives`, `Programs`, `Documents`), clipboard URL monitoring, silent Windows startup (`--minimized`), and system tray controls.
- **🌍 Multi-Language UI (`EN / TR`)**: Auto-detects system locale with instant one-click switching in the top bar or Settings modal.

---

## Architecture

```mermaid
flowchart LR
    Browser["Browser Extension\n(Chrome / Edge / Brave / Firefox / Zen)"]
    NativeHost["velodm-native-host.exe\n(Native Messaging stdio)"]
    Bridge["Localhost Bridge\n(127.0.0.1 Axum + X-VeloDM-Token)"]
    Engine["Rust Download Engine\n(Tokio + Reqwest + Token Bucket)"]
    Media["Media Sidecars\n(yt-dlp + ffmpeg)"]
    DB["SQLite Persistence\n(%LOCALAPPDATA%\\VeloDM\\velodm.db)"]
    UI["Tauri v2 WebView UI\n(React 19 + TypeScript + Tailwind v4)"]

    Browser -->|stdio JSON| NativeHost
    NativeHost -->|Auto-wake + HTTP| Bridge
    Browser -.->|HTTP Fallback| Bridge
    Bridge --> Engine
    UI <-->|Tauri IPC & Events| Engine
    Engine --> Media
    Engine <--> DB
```

| Layer | Path | Responsibility |
| --- | --- | --- |
| **Frontend UI** | `src/` | React 19, TypeScript, Tailwind CSS v4, Lucide icons, EN/TR i18n (`src/lib/i18n.tsx`) |
| **Core Engine** | `src-tauri/src/engine/` | Multi-segment worker pool, HTTP prober, token-bucket speed limiter, file assembly |
| **App Services** | `src-tauri/src/` | SQLite (`db.rs`), Axum bridge (`bridge.rs`), media runner (`media.rs`), scheduler (`scheduler.rs`), clipboard watcher, tray & autostart |
| **Native Host** | `src-tauri/src/bin/native_host.rs` | Isolated launcher outside browser Job Objects + Native Messaging relay |
| **Extensions** | `browser-extension/` & `browser-extension-firefox/` | Manifest V3 (Chromium) and Gecko/Firefox/Zen extensions |

---

## Quick Start / Build from Source

### Prerequisites
- **Windows 10 / 11** (WebView2 runtime pre-installed)
- **Node.js 20+** & `npm`
- **Rust** stable toolchain (`rustup` + MSVC Build Tools)

### 1. Clone & Install Dependencies
```powershell
git clone https://github.com/KynTrLabs/velodm.git
cd velodm
npm install
```

### 2. Fetch Media Sidecars (`yt-dlp` & `ffmpeg`)
> Sidecar executables are excluded from Git to keep the repository lean. Run the setup script once to download the latest official Windows builds into `src-tauri/binaries/`:

```powershell
.\scripts\setup-sidecars.ps1
```

### 3. Run in Development Mode
```powershell
npm run tauri dev
```

### 4. Build Production Binaries
```powershell
# Build the Tauri desktop app & installer
npm run tauri build

# Build the Native Messaging Host executable
cargo build --release --manifest-path src-tauri/Cargo.toml --bin velodm-native-host
```

---

## Browser Extension Setup

### Chromium (Google Chrome, Microsoft Edge, Brave)
1. Open `chrome://extensions` (or `edge://extensions` / `brave://extensions`).
2. Enable **Developer mode**.
3. Click **Load unpacked** and select the `browser-extension/` folder.
4. Copy the generated 32-character Extension ID and register the Native Messaging Host:
   ```powershell
   .\scripts\install-native-host.ps1 -ExtensionId "<YOUR_EXTENSION_ID>"
   ```

### Firefox & Zen Browser
1. Open `about:debugging#/runtime/this-firefox`.
2. Click **Load Temporary Add-on…** and select `browser-extension-firefox/manifest.json`.
3. Register the Mozilla Native Messaging Host (default Gecko ID `velodm@local.ext`):
   ```powershell
   .\scripts\install-native-host.ps1
   ```

> **Tip:** If you prefer the HTTP fallback bridge without Native Messaging, open VeloDM → **Settings & Bridge**, copy the `X-VeloDM-Token`, and paste it into the extension popup.

---

## Demo & Screenshots

<div align="center">
  <img src="./docs/media/velodm-preview.gif" alt="VeloDM Live Multi-Segment Download Engine Demo" width="100%" />
</div>

<br />

| Main Dashboard & 8-Segment Visualizer (EN) | Media & 4K Stream Downloader (`yt-dlp`) |
| :---: | :---: |
| ![VeloDM Dashboard EN](./docs/media/dashboard-en.png) | ![VeloDM Media Downloader](./docs/media/media-downloader-en.png) |

| Turkish Interface (TR) |
| :---: |
| ![VeloDM Dashboard TR](./docs/media/dashboard-tr.png) |

---

## Roadmap

- [ ] Signed Windows installer (NSIS / MSI) via GitHub Actions CI/CD
- [ ] Chrome Web Store & Firefox Add-ons (AMO) official extension publishing
- [ ] macOS & Linux cross-platform builds
- [ ] Checksum verification (`SHA-256` / `MD5`) after download completion
- [ ] Batch URL import (`.txt` / `.csv` / wildcard ranges)
- [ ] Proxy (HTTP / SOCKS5) and custom authentication profiles

---

## Contributing & Security

- Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.
- Found a security issue? Please review [SECURITY.md](SECURITY.md) for responsible disclosure instructions.

---

## License

VeloDM is licensed under the **MIT License** — see [LICENSE](LICENSE) for details.

Copyright © 2026 **KynTrLabs**
