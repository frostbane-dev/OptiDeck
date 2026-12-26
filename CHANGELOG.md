# Changelog

All notable changes to **OptiDeck** are documented in this file.

## [1.0.0] - 2026-12-26

### Added
- **Games / Install:** Visual game library with search, drag-and-drop support, custom cover art, smart executable detection (including `Binaries/Win64`), automatic Proxy DLL recommendation, quick presets (`Minimal`, `Standard`, `Full Stack`), batch updates from cache, and a built-in `OptiScaler.ini` editor.
- **Downloads & Cache:** Modular `sources.json` catalog with direct GitHub Releases downloads, real-time progress, Markdown release notes, OptiScaler channel switching (*Nightly*, *Stable*, *cdozdil Fork*), custom `OptiScaler.dll` override, user-defined `custom_mods.json` repos, GitHub PAT support, and Portable Pack export.
- **Safety & Rollback:** `SHA-256` integrity checks, automatic backups in `_opti_backup/`, per-game `_opti_manifest.json`, automatic rollback on failure, clean uninstall, and preventive ReShade / Anti-Cheat detection.
- **Activity Log & Cross-Platform:** Real-time console (`INFO`, `OK`, `WARN`, `ERR`), bilingual UI (`EN` / `ES`), `crash.log` capture, and one-click `WINEDLLOVERRIDES` copy for Linux / SteamOS / Proton.
