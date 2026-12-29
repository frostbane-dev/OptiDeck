# Changelog

All notable changes to **OptiDeck** are documented in this file.

## [1.3.1] - 2026-12-29

### Fixed
- **Linux WebKitGTK + NVIDIA blurry text:** Automatically sets `WEBKIT_DISABLE_COMPOSITING_MODE=1` on Linux (`#[cfg(target_os = "linux")]`) unless already overridden by the user, and adds `text-rendering: optimizeLegibility;` alongside `-webkit-font-smoothing: antialiased;` in `src/styles.css` for crisp UI rendering on KDE Plasma / Wayland / X11.
- **Dynamic sidebar version label:** Replaced the previously hardcoded `v1.2.0` sidebar version with Tauri's `getVersion()` (with `package.json` fallback) so the displayed version always matches the installed release.
- **Preserve custom `OptiScaler.ini` values:** Keeps `DX12 Upscaler` and `Frame Gen (FGType)` selectors strictly limited to valid native `OptiScaler.ini` keys while displaying and preserving any pre-existing custom `Dx12Upscaler=` or `FGType=` values verbatim when saving other INI changes.

## [1.3.0] - 2026-12-29

### Fixed
- **Linux WebKitGTK blank `<select>` dropdowns:** Replaced native dropdowns across the app (`PROXY DLL`, `Menu Key`, `Upscaler DLL Version Selector`, `OptiScaler Channel`, and custom mod target selector) with a dark custom `DarkSelect` component and explicit `color-scheme: dark` CSS rules so options never render blank on KDE Plasma / WebKitGTK.
- **Misaligned checkboxes in `MODS READY IN CACHE`:** Added consistent custom CSS checkbox styling with centered checkmarks across Linux WebKitGTK and Windows WebView2.

### Added
- **In-place DLL & Proxy Hot-Swap:** Swap the active `PROXY DLL` (`dxgi.dll`, `winmm.dll`, `version.dll`, etc.) or replace individual upscaler binaries (`amd_fidelityfx_upscaler_dx12.dll`, `nvngx_dlss.dll`, `libxess.dll`) directly on an already-installed game without uninstalling/reinstalling or overwriting clean original backups in `_opti_backup/`.
- **Steam & Heroic Launcher Environment Guides (Linux / Proton):** Expanded the launch helper with dedicated tabs for **Steam Launch Options** (`WINEDLLOVERRIDES="<proxy>=n,b" PROTON_ENABLE_NVAPI=1 PROTON_HIDE_NVIDIA_GPU=0 DXVK_ENABLE_NVAPI=1 %command%`) and **Heroic Games Launcher Environment Variables** (`KEY = VALUE` with per-variable and copy-all buttons).
- **Global Default & Per-Game `OptiScaler.ini` Profiles:** Extended the Quick `OptiScaler.ini` Editor with a Global / Default profile (auto-applied to new installs), per-game direct editing, `DX12 Upscaler` / `FGType` / `Streamline Spoofing` / `Load ASI Plugins` controls, and new real-world presets (`MFG Unlocker`, `Upscaler DLSS`, `Streamline DLSS`) alongside existing presets.
- **Read-Only Heroic Games Launcher NVAPI Check (Linux):** Automatically inspects Heroic's `GamesConfig/*.json` and Wine prefix (`nvapi64.dll`) in strictly read-only mode to display a non-intrusive warning if `autoInstallDxvkNvapi` or `nvapi64.dll` is missing.

### Changed
- **Linux `Launch` button behavior:** Disabled direct `.exe` launching on Linux (guarded with `#[cfg(target_os = "linux")]`) and added a clear notice instructing users to launch games through Steam, Heroic, or Lutris so Proton/Wine applies the required environment variables. Windows direct launching remains unchanged.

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
