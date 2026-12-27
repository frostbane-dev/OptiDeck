<p align="center">
  <img src="docs/banner.svg" alt="OptiDeck — Modular OptiScaler & Frame-Gen Manager" width="100%" />
</p>

<p align="center">
  <strong>English</strong> | <a href="docs/README.es.md">Español</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Version-v1.1.0-06b6d4?style=flat-square&labelColor=11151d" alt="Version v1.1.0" />
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-1e293b?style=flat-square&labelColor=11151d" alt="Windows and Linux" />
  <img src="https://img.shields.io/badge/Built%20with-Tauri%20v2%20%2B%20Rust-8b5cf6?style=flat-square&labelColor=11151d" alt="Tauri v2 + Rust" />
  <img src="https://img.shields.io/badge/License-MIT-0ea5e9?style=flat-square&labelColor=11151d" alt="MIT License" />
</p>

<p align="center">
  Modular desktop manager for <strong>OptiScaler v10</strong> and upscaling / frame-generation mods (DLSS, XeSS, FSR3/XeFG) on <strong>Windows 11</strong> and <strong>Linux / SteamOS / Proton</strong>.<br />
  Built to install, configure, and update components cleanly and reversibly in single-player games.
</p>

---

## Key Features

### Games / Install
- Visual game library with search, drag-and-drop support, custom cover art, and automatic icon extraction.
- Smart executable detection (including `Binaries/Win64`), case-insensitive Linux scanning, and automatic Proxy DLL recommendation (`dxgi.dll`, `winmm.dll`, `version.dll`, etc.).
- Quick presets (`Minimal`, `Standard`, `Full Stack`), batch cache updates across installed games, and a built-in `OptiScaler.ini` editor.

### Downloads & Cache
- Modular catalog (`sources.json`) with direct GitHub Releases downloads, real-time progress, and Markdown release notes.
- Support for OptiScaler channels (*Nightly*, *Stable*, *cdozdil Fork*), custom `OptiScaler.dll` overrides, user-defined repositories (`custom_mods.json`), and GitHub PATs.
- Configurable local cache management, local mod imports, and **Portable Pack** export.

### Activity Log
- Real-time console with severity levels (`INFO`, `OK`, `WARN`, `ERR`), error counter, clipboard copy, and bilingual UI (`EN` / `ES`).
- Automatic fatal error capture to `crash.log`.

### Safety & Rollback
- `SHA-256` integrity verification, automatic backups in `_opti_backup/`, and a per-game `_opti_manifest.json`.
- **Automatic rollback** on installation failure and clean uninstall with no leftover files.
- Preventive detection of ReShade and Anti-Cheat systems before modifying any game directory.

---

## Installation

Download the package for your platform from **[Releases](https://github.com/frostbane-dev/OptiDeck/releases)**:

- **Windows (x64):** `.msi` installer, `-setup.exe` (NSIS), or standalone `optideck.exe`.
- **Linux / SteamOS (x64):** `.AppImage` (`chmod +x OptiDeck*.AppImage`) or `.deb` package (`sudo apt install ./OptiDeck*.deb`).
- **Checksum verification:** Every Release includes a `SHA256SUMS.txt` file with the SHA-256 hashes of all installers and executables.

---

## Quick Start

1. Open **Downloads & Cache** and download the recommended components.
2. Go to **Games** and add or drag-and-drop your game folder.
3. Review the suggested **Proxy DLL**, pick a preset or individual mods, and click **Install**.
4. *(Linux / Proton)* Copy the launch option using the built-in button and paste it into the game's Steam launch options:
   ```bash
   WINEDLLOVERRIDES="<proxy>=n,b" %command%
   ```

> **Important:** Use OptiDeck only with **single-player / offline** games—never in multiplayer titles protected by Anti-Cheat.

---

## Build from Source

Requirements: **Node.js 20+**, **Rust 1.77.2+**, and WebKitGTK/Tauri system dependencies on Linux.

```bash
npm install
npm run tauri dev
npm run tauri build
```
