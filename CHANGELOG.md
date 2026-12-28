# Changelog

All notable changes to **OptiDeck** are documented in this file.

## [1.2.0] - 2026-12-28

### Changed
- **Svalen-style 2:3 vertical game cards:** Redesigned the main Games view into vertical 2:3 poster cards featuring glassmorphism, status badges, bottom gradient overlays with micro-info, and manual cover art replacement.

### Added
- **Built-in Auto-Updater (`tauri-plugin-updater`):** Checks GitHub Releases (`latest.json`) silently in the background on startup and displays a subtle update banner with one-click download, install, and automatic restart.
- **Automatic Library Scanner (`Scan Libraries`):** Automatically discovers installed games from Steam, Epic Games, Heroic, and Lutris across Windows and Linux, with automatic local Steam cover art detection and duplicate prevention.
- **Integrated per-game `OptiScaler.log` viewer:** Built-in log modal per game with 2s auto-refresh, quick filters (`ERR`, `WARN`, `DLSS`, `FG`), live search, and one-click copy to clipboard.
- **Benchmark Comparator (CSV / JSON):** Side-by-side benchmark comparison compatible with MangoHud, CapFrameX, and MSI Afterburner captures.

## [1.1.1] - 2026-12-27

### Added
- **Manual per-game executable (`.exe`) selector:** Added a `Change .exe...` / `Cambiar .exe...` button in each game's configuration view to manually pick the main `.exe` inside the game folder (persisted in the Rust backend across restarts) while keeping the DLL installation directory clearly displayed.

## [1.1.0] - 2026-12-27

### Added
- **Saveable `OptiScaler.ini` presets:** Save, rename, delete, and apply reusable INI profiles across games in 1 click.
- **Per-game upscaler DLL version selector:** Store multiple local versions of FSR (`amd_fidelityfx_upscaler_dx12.dll`), DLSS (`nvngx_dlss.dll`), and XeSS (`libxess.dll`) for instant A/B testing without overwriting the global cache.
- **Conflicting mods warning:** Non-blocking pre-install alert when combining custom OptiScaler forks/DLLs with Frame Generation or hook-sensitive plugins (OptiPatcher, MFG Unlocker, NoExcuse-FG, etc.).
- **Benchmark comparator (CSV / JSON):** Lightweight tab to import MangoHud, CapFrameX, or MSI Afterburner captures and compare Avg FPS, 1% lows, 0.1% lows, and frametime side by side.

## [1.0.0] - 2026-12-26

### Added
- **Games / Install:** Visual game library with search, drag-and-drop support, custom cover art, smart executable detection (including `Binaries/Win64`), automatic Proxy DLL recommendation, quick presets (`Minimal`, `Standard`, `Full Stack`), batch updates from cache, and a built-in `OptiScaler.ini` editor.
- **Downloads & Cache:** Modular `sources.json` catalog with direct GitHub Releases downloads, real-time progress, Markdown release notes, OptiScaler channel switching (*Nightly*, *Stable*, *cdozdil Fork*), custom `OptiScaler.dll` override, user-defined `custom_mods.json` repos, GitHub PAT support, and Portable Pack export.
- **Safety & Rollback:** `SHA-256` integrity checks, automatic backups in `_opti_backup/`, per-game `_opti_manifest.json`, automatic rollback on failure, clean uninstall, and preventive ReShade / Anti-Cheat detection.
- **Activity Log & Cross-Platform:** Real-time console (`INFO`, `OK`, `WARN`, `ERR`), bilingual UI (`EN` / `ES`), `crash.log` capture, and one-click `WINEDLLOVERRIDES` copy for Linux / SteamOS / Proton.
