use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredGame {
    pub name: String,
    pub install_dir: PathBuf,
    pub source: String,
    pub app_id: Option<String>,
    pub cover_path: Option<PathBuf>,
}

/// Normalizes a filesystem path for case-insensitive deduplication.
fn normalize_path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

/// Scans installed game libraries on the current OS (Steam, Epic Games, Heroic, Lutris).
pub fn scan_installed_libraries() -> Vec<DiscoveredGame> {
    let mut found: Vec<DiscoveredGame> = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();

    let mut push_unique = |game: DiscoveredGame| {
        if !game.install_dir.is_dir() {
            return;
        }
        let key = normalize_path_key(&game.install_dir);
        if key.is_empty() || !seen_paths.insert(key) {
            return;
        }
        found.push(game);
    };

    // 1. Steam (Windows & Linux, including Flatpak)
    for g in scan_steam_libraries() {
        push_unique(g);
    }

    // 2. Epic Games Launcher (Windows)
    #[cfg(target_os = "windows")]
    for g in scan_epic_windows() {
        push_unique(g);
    }

    // 3. Heroic Games Launcher (Windows & Linux)
    for g in scan_heroic_libraries() {
        push_unique(g);
    }

    // 4. Lutris (Linux)
    #[cfg(target_os = "linux")]
    for g in scan_lutris_linux() {
        push_unique(g);
    }

    found.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    found
}

// ============================================================================
// STEAM SCANNER (Windows & Linux + Flatpak + Vertical Cover Detection)
// ============================================================================

fn detect_steam_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut add_root = |p: PathBuf| {
        if p.is_dir() {
            let key = normalize_path_key(&p);
            if seen.insert(key) {
                roots.push(p);
            }
        }
    };

    #[cfg(target_os = "windows")]
    {
        // Try reading SteamPath from Windows registry first
        if let Some(reg_path) = query_windows_steam_registry() {
            add_root(reg_path);
        }
        // Standard fallback locations
        if let Ok(pf86) = std::env::var("PROGRAMFILES(X86)") {
            add_root(PathBuf::from(pf86).join("Steam"));
        }
        if let Ok(pf) = std::env::var("PROGRAMFILES") {
            add_root(PathBuf::from(pf).join("Steam"));
        }
        for drive in ["C", "D", "E", "F", "G"] {
            add_root(PathBuf::from(format!("{drive}:\\Steam")));
            add_root(PathBuf::from(format!("{drive}:\\Program Files (x86)\\Steam")));
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let h = PathBuf::from(home);
            add_root(h.join(".local/share/Steam"));
            add_root(h.join(".steam/steam"));
            add_root(h.join(".steam/root"));
            // Flatpak Steam paths
            add_root(h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
            add_root(h.join(".var/app/com.valvesoftware.Steam/data/Steam"));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            add_root(PathBuf::from(home).join("Library/Application Support/Steam"));
        }
    }

    roots
}

#[cfg(target_os = "windows")]
fn query_windows_steam_registry() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let keys = [
        (r"HKCU\Software\Valve\Steam", "SteamPath"),
        (r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
        (r"HKLM\SOFTWARE\Valve\Steam", "InstallPath"),
    ];

    for (key, value_name) in keys {
        let Ok(out) = std::process::Command::new("reg")
            .args(["query", key, "/v", value_name])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines() {
            if let Some(idx) = line.find("REG_SZ") {
                let raw = line[idx + "REG_SZ".len()..].trim();
                if !raw.is_empty() {
                    let p = PathBuf::from(raw.replace('/', "\\"));
                    if p.is_dir() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

fn scan_steam_libraries() -> Vec<DiscoveredGame> {
    let steam_roots = detect_steam_roots();
    if steam_roots.is_empty() {
        return Vec::new();
    }

    let mut games: Vec<DiscoveredGame> = Vec::new();
    let mut visited_libs: HashSet<String> = HashSet::new();

    for steam_root in &steam_roots {
        let mut library_folders: Vec<PathBuf> = vec![steam_root.clone()];

        let vdf_candidates = [
            steam_root.join("steamapps").join("libraryfolders.vdf"),
            steam_root.join("config").join("libraryfolders.vdf"),
        ];
        for vdf_path in &vdf_candidates {
            if let Ok(content) = std::fs::read_to_string(vdf_path) {
                for parsed in parse_steam_library_folders_vdf(&content) {
                    library_folders.push(parsed);
                }
            }
        }

        let librarycache_dir = steam_root.join("appcache").join("librarycache");

        for lib in library_folders {
            let steamapps = lib.join("steamapps");
            if !steamapps.is_dir() {
                continue;
            }
            let lib_key = normalize_path_key(&steamapps);
            if !visited_libs.insert(lib_key) {
                continue;
            }

            let Ok(entries) = std::fs::read_dir(&steamapps) else {
                continue;
            };
            for entry in entries.filter_map(Result::ok) {
                let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                    continue;
                }
                let Ok(acf_text) = std::fs::read_to_string(entry.path()) else {
                    continue;
                };
                let Some((appid, name, installdir)) = parse_steam_appmanifest_acf(&acf_text) else {
                    continue;
                };
                if is_steam_non_game_tool(&appid, &name) {
                    continue;
                }

                let game_dir = steamapps.join("common").join(&installdir);
                if !game_dir.is_dir() {
                    continue;
                }

                let cover_path = find_steam_vertical_cover(&librarycache_dir, &appid);
                games.push(DiscoveredGame {
                    name,
                    install_dir: game_dir,
                    source: "Steam".to_string(),
                    app_id: Some(appid),
                    cover_path,
                });
            }
        }
    }

    games
}

fn is_steam_non_game_tool(appid: &str, name: &str) -> bool {
    const IGNORED_APPIDS: &[&str] = &[
        "228980",  // Steamworks Common Redistributables
        "1070560", // Steam Linux Runtime 1.0 (scout)
        "1391110", // Steam Linux Runtime 2.0 (soldier)
        "1628350", // Steam Linux Runtime 3.0 (sniper)
        "1493710", // Proton Experimental
        "1887720", // Proton 7.0
        "2348590", // Proton 8.0
        "2805730", // Proton 9.0
        "3658110", // Proton 10.0
    ];
    if IGNORED_APPIDS.contains(&appid) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    lower.starts_with("proton ")
        || lower == "proton experimental"
        || lower == "proton hotfix"
        || lower.starts_with("steam linux runtime")
        || lower.starts_with("steamworks common")
}

/// Extracts quoted key-value pairs from a Valve VDF/ACF line (e.g. `"path"  "D:\\Steam"`).
fn parse_vdf_kv_line(line: &str) -> Option<(String, String)> {
    let mut parts: Vec<String> = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            let mut buf = String::new();
            while let Some(nc) = chars.next() {
                if nc == '\\' {
                    if let Some(escaped) = chars.next() {
                        match escaped {
                            '\\' => buf.push('\\'),
                            '"' => buf.push('"'),
                            'n' => buf.push('\n'),
                            't' => buf.push('\t'),
                            other => {
                                buf.push('\\');
                                buf.push(other);
                            }
                        }
                    }
                } else if nc == '"' {
                    break;
                } else {
                    buf.push(nc);
                }
            }
            parts.push(buf);
            if parts.len() == 2 {
                break;
            }
        }
    }
    if parts.len() == 2 {
        Some((parts.remove(0), parts.remove(0)))
    } else {
        None
    }
}

pub fn parse_steam_library_folders_vdf(content: &str) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    for line in content.lines() {
        if let Some((k, v)) = parse_vdf_kv_line(line.trim()) {
            if k.eq_ignore_ascii_case("path") && !v.trim().is_empty() {
                folders.push(PathBuf::from(v.trim()));
            }
        }
    }
    folders
}

pub fn parse_steam_appmanifest_acf(content: &str) -> Option<(String, String, String)> {
    let mut appid: Option<String> = None;
    let mut name: Option<String> = None;
    let mut installdir: Option<String> = None;

    for line in content.lines() {
        if let Some((k, v)) = parse_vdf_kv_line(line.trim()) {
            if k.eq_ignore_ascii_case("appid") && appid.is_none() {
                appid = Some(v);
            } else if k.eq_ignore_ascii_case("name") && name.is_none() {
                name = Some(v);
            } else if k.eq_ignore_ascii_case("installdir") && installdir.is_none() {
                installdir = Some(v);
            }
        }
    }

    match (appid, name, installdir) {
        (Some(a), Some(n), Some(d)) if !a.is_empty() && !n.is_empty() && !d.is_empty() => {
            Some((a, n, d))
        }
        _ => None,
    }
}

/// Attempts to locate Steam's local vertical 2:3 cover (`library_600x900.jpg` or `library_capsule.jpg`).
pub fn find_steam_vertical_cover(librarycache_dir: &Path, appid: &str) -> Option<PathBuf> {
    if !librarycache_dir.is_dir() {
        return None;
    }

    // Classic flat layout in appcache/librarycache/
    let direct_candidates = [
        format!("{appid}_library_600x900.jpg"),
        format!("{appid}_library_600x900_2x.jpg"),
        format!("{appid}_library_capsule.jpg"),
        format!("{appid}_library_600x900.png"),
    ];
    for file in direct_candidates {
        let p = librarycache_dir.join(file);
        if p.is_file() {
            return Some(p);
        }
    }

    // Modern Steam subfolder layout: appcache/librarycache/<appid>/...
    let app_dir = librarycache_dir.join(appid);
    if app_dir.is_dir() {
        let sub_candidates = [
            "library_600x900.jpg",
            "library_600x900_2x.jpg",
            "library_capsule.jpg",
            "library_600x900.png",
        ];
        for file in sub_candidates {
            let p = app_dir.join(file);
            if p.is_file() {
                return Some(p);
            }
        }

        // Steam 2024+ hashed subdirectories: appcache/librarycache/<appid>/<hash>/library_600x900.jpg
        if let Ok(entries) = std::fs::read_dir(&app_dir) {
            for entry in entries.filter_map(Result::ok) {
                let ep = entry.path();
                if ep.is_file() {
                    let lower = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if (lower.contains("library_600x900") || lower.contains("library_capsule"))
                        && (lower.ends_with(".jpg") || lower.ends_with(".png"))
                    {
                        return Some(ep);
                    }
                } else if ep.is_dir() {
                    for file in sub_candidates {
                        let nested = ep.join(file);
                        if nested.is_file() {
                            return Some(nested);
                        }
                    }
                }
            }
        }
    }

    None
}

// ============================================================================
// EPIC GAMES LAUNCHER (Windows Manifests/*.item)
// ============================================================================

#[cfg(target_os = "windows")]
fn scan_epic_windows() -> Vec<DiscoveredGame> {
    let mut dirs = Vec::new();
    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        dirs.push(
            PathBuf::from(pd)
                .join("Epic")
                .join("EpicGamesLauncher")
                .join("Data")
                .join("Manifests"),
        );
    }
    let fallback = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    if !dirs.iter().any(|d| normalize_path_key(d) == normalize_path_key(&fallback)) {
        dirs.push(fallback);
    }

    let mut games = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| !e.eq_ignore_ascii_case("item"))
                .unwrap_or(true)
            {
                continue;
            }
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Some(g) = parse_epic_manifest_item(&raw) {
                    games.push(g);
                }
            }
        }
    }
    games
}

pub fn parse_epic_manifest_item(raw: &str) -> Option<DiscoveredGame> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    if val
        .get("bIsIncompleteInstall")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return None;
    }
    let name = val
        .get("DisplayName")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let install_loc = val
        .get("InstallLocation")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let app_id = val
        .get("AppName")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    Some(DiscoveredGame {
        name,
        install_dir: PathBuf::from(install_loc),
        source: "Epic Games".to_string(),
        app_id,
        cover_path: None,
    })
}

// ============================================================================
// HEROIC GAMES LAUNCHER (Windows & Linux + Flatpak)
// ============================================================================

fn detect_heroic_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let p = PathBuf::from(appdata).join("heroic");
            if p.is_dir() {
                roots.push(p);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let h = PathBuf::from(home);
            for candidate in [
                h.join(".config/heroic"),
                h.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
            ] {
                if candidate.is_dir() {
                    roots.push(candidate);
                }
            }
        }
    }
    roots
}

fn scan_heroic_libraries() -> Vec<DiscoveredGame> {
    let mut games = Vec::new();
    for root in detect_heroic_roots() {
        // 1. Epic games via Legendary
        let legendary_installed = root
            .join("legendaryConfig")
            .join("legendary")
            .join("installed.json");
        if let Ok(raw) = std::fs::read_to_string(&legendary_installed) {
            games.extend(parse_heroic_legendary_installed(&raw));
        }

        // 2. GOG games via Heroic
        let gog_installed = root.join("gog_store").join("installed.json");
        if let Ok(raw) = std::fs::read_to_string(&gog_installed) {
            let titles = load_heroic_gog_titles(&root.join("store_cache").join("gog_library.json"));
            games.extend(parse_heroic_gog_installed(&raw, &titles));
        }

        // 3. Sideloaded apps
        let sideload = root.join("sideload_apps").join("library.json");
        if let Ok(raw) = std::fs::read_to_string(&sideload) {
            games.extend(parse_heroic_sideload_library(&raw));
        }
    }
    games
}

pub fn parse_heroic_legendary_installed(raw: &str) -> Vec<DiscoveredGame> {
    let mut out = Vec::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return out;
    };
    let Some(map) = val.as_object() else {
        return out;
    };
    for (app_name, entry) in map {
        if entry.get("is_dlc").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let Some(install_path) = entry
            .get("install_path")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
        else {
            continue;
        };
        let title = entry
            .get("title")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(app_name.as_str())
            .to_string();
        out.push(DiscoveredGame {
            name: title,
            install_dir: PathBuf::from(install_path),
            source: "Heroic".to_string(),
            app_id: Some(app_name.clone()),
            cover_path: None,
        });
    }
    out
}

fn load_heroic_gog_titles(path: &Path) -> HashMap<String, String> {
    let mut titles = HashMap::new();
    let Ok(raw) = std::fs::read_to_string(path) else {
        return titles;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return titles;
    };
    if let Some(arr) = val.get("games").and_then(|v| v.as_array()) {
        for item in arr {
            if let (Some(id), Some(title)) = (
                item.get("app_name").and_then(|v| v.as_str()),
                item.get("title").and_then(|v| v.as_str()),
            ) {
                titles.insert(id.to_string(), title.to_string());
            }
        }
    }
    titles
}

pub fn parse_heroic_gog_installed(
    raw: &str,
    titles: &HashMap<String, String>,
) -> Vec<DiscoveredGame> {
    let mut out = Vec::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return out;
    };
    let Some(arr) = val.get("installed").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in arr {
        if entry.get("is_dlc").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let Some(install_path) = entry
            .get("install_path")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
        else {
            continue;
        };
        let app_id = entry
            .get("appName")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let p = PathBuf::from(install_path);
        let name = app_id
            .as_ref()
            .and_then(|id| titles.get(id).cloned())
            .or_else(|| {
                entry
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            })
            .or_else(|| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "GOG Game".to_string());

        out.push(DiscoveredGame {
            name,
            install_dir: p,
            source: "Heroic".to_string(),
            app_id,
            cover_path: None,
        });
    }
    out
}

fn parse_heroic_sideload_library(raw: &str) -> Vec<DiscoveredGame> {
    let mut out = Vec::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return out;
    };
    let Some(arr) = val.get("games").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in arr {
        let Some(title) = entry
            .get("title")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
        else {
            continue;
        };
        let dir = entry
            .get("folder_name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                entry
                    .get("install")
                    .and_then(|i| i.get("executable"))
                    .and_then(|v| v.as_str())
                    .and_then(|exe| Path::new(exe).parent().map(Path::to_path_buf))
            });
        if let Some(install_dir) = dir {
            out.push(DiscoveredGame {
                name: title.to_string(),
                install_dir,
                source: "Heroic".to_string(),
                app_id: entry
                    .get("app_name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                cover_path: None,
            });
        }
    }
    out
}

// ============================================================================
// LUTRIS (Linux ~/.config/lutris/games/*.yml + Flatpak)
// ============================================================================

#[cfg(target_os = "linux")]
fn scan_lutris_linux() -> Vec<DiscoveredGame> {
    let mut games = Vec::new();
    let Ok(home) = std::env::var("HOME") else {
        return games;
    };
    let h = PathBuf::from(home);
    let dirs = [
        h.join(".config/lutris/games"),
        h.join(".var/app/net.lutris.Lutris/config/lutris/games"),
    ];

    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if ext != "yml" && ext != "yaml" {
                continue;
            }
            if let Ok(raw) = std::fs::read_to_string(&path) {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Lutris Game");
                if let Some(g) = parse_lutris_game_yml(&raw, stem) {
                    games.push(g);
                }
            }
        }
    }
    games
}

pub fn parse_lutris_game_yml(raw: &str, file_stem: &str) -> Option<DiscoveredGame> {
    let mut in_game_section = false;
    let mut exe: Option<PathBuf> = None;
    let mut working_dir: Option<PathBuf> = None;
    let mut explicit_name: Option<String> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            in_game_section = trimmed == "game:";
            if let Some(val) = trimmed.strip_prefix("name:") {
                let cleaned = val.trim().trim_matches(|c| c == '\'' || c == '"');
                if !cleaned.is_empty() {
                    explicit_name = Some(cleaned.to_string());
                }
            }
            continue;
        }

        if in_game_section {
            if let Some(val) = trimmed.strip_prefix("exe:") {
                let cleaned = val.trim().trim_matches(|c| c == '\'' || c == '"');
                if !cleaned.is_empty() {
                    exe = Some(PathBuf::from(cleaned));
                }
            } else if let Some(val) = trimmed.strip_prefix("working_dir:") {
                let cleaned = val.trim().trim_matches(|c| c == '\'' || c == '"');
                if !cleaned.is_empty() {
                    working_dir = Some(PathBuf::from(cleaned));
                }
            }
        }
    }

    let install_dir = working_dir.or_else(|| {
        exe.as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
    })?;

    // Clean up Lutris slug like "cyberpunk-2077-1701234567" -> "Cyberpunk 2077"
    let fallback_name = {
        let parts: Vec<&str> = file_stem.split('-').collect();
        let trimmed_parts = if parts.len() > 1
            && parts
                .last()
                .map(|s| s.chars().all(|c| c.is_ascii_digit()))
                .unwrap_or(false)
        {
            &parts[..parts.len() - 1]
        } else {
            &parts[..]
        };
        trimmed_parts
            .iter()
            .filter(|s| !s.is_empty())
            .map(|w| {
                let mut cs = w.chars();
                match cs.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + cs.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    };

    let name = explicit_name.unwrap_or_else(|| {
        if fallback_name.is_empty() {
            file_stem.to_string()
        } else {
            fallback_name
        }
    });

    Some(DiscoveredGame {
        name,
        install_dir,
        source: "Lutris".to_string(),
        app_id: None,
        cover_path: None,
    })
}

// ============================================================================
// HEROIC READ-ONLY NVAPI / WINE PREFIX CHECK (LINUX ONLY)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroicNvapiCheck {
    pub is_heroic_game: bool,
    pub app_name: Option<String>,
    pub missing_auto_install_nvapi: bool,
    pub missing_nvapi64_dll: bool,
    pub wine_prefix: Option<String>,
}

/// Read-only check for Heroic Games Launcher on Linux.
/// Never writes to or modifies any Heroic config or Wine prefix files.
#[cfg(target_os = "linux")]
pub fn check_heroic_nvapi_readonly(game_root: &Path) -> Option<HeroicNvapiCheck> {
    for root in detect_heroic_roots() {
        if let Some(check) = check_heroic_nvapi_in_root(&root, game_root) {
            return Some(check);
        }
    }
    None
}

#[cfg(not(target_os = "linux"))]
pub fn check_heroic_nvapi_readonly(_game_root: &Path) -> Option<HeroicNvapiCheck> {
    None
}

#[cfg(any(target_os = "linux", test))]
fn paths_match_or_contain(a: &Path, b: &Path) -> bool {
    let ka = normalize_path_key(a);
    let kb = normalize_path_key(b);
    if ka.is_empty() || kb.is_empty() {
        return false;
    }
    ka == kb
        || ka.starts_with(&format!("{kb}/"))
        || kb.starts_with(&format!("{ka}/"))
}

#[cfg(any(target_os = "linux", test))]
fn expand_tilde_path(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(raw)
}

#[cfg(any(target_os = "linux", test))]
fn has_nvapi64_in_prefix(prefix: &Path) -> bool {
    let candidates = [
        prefix.join("drive_c").join("windows").join("system32"),
        prefix
            .join("pfx")
            .join("drive_c")
            .join("windows")
            .join("system32"),
    ];
    for sys32 in candidates {
        let Ok(entries) = std::fs::read_dir(&sys32) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            if entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case("nvapi64.dll")
            {
                return true;
            }
        }
    }
    false
}

#[cfg(any(target_os = "linux", test))]
fn find_heroic_app_name_in_root(heroic_root: &Path, game_root: &Path) -> Option<String> {
    // 1. Epic games via Legendary
    let legendary_installed = heroic_root
        .join("legendaryConfig")
        .join("legendary")
        .join("installed.json");
    if let Ok(raw) = std::fs::read_to_string(&legendary_installed) {
        for g in parse_heroic_legendary_installed(&raw) {
            if paths_match_or_contain(&g.install_dir, game_root) {
                if let Some(id) = g.app_id {
                    return Some(id);
                }
            }
        }
    }

    // 2. GOG games via Heroic
    let gog_installed = heroic_root.join("gog_store").join("installed.json");
    if let Ok(raw) = std::fs::read_to_string(&gog_installed) {
        let titles = load_heroic_gog_titles(&heroic_root.join("store_cache").join("gog_library.json"));
        for g in parse_heroic_gog_installed(&raw, &titles) {
            if paths_match_or_contain(&g.install_dir, game_root) {
                if let Some(id) = g.app_id {
                    return Some(id);
                }
            }
        }
    }

    // 3. Sideloaded apps
    let sideload = heroic_root.join("sideload_apps").join("library.json");
    if let Ok(raw) = std::fs::read_to_string(&sideload) {
        for g in parse_heroic_sideload_library(&raw) {
            if paths_match_or_contain(&g.install_dir, game_root) {
                if let Some(id) = g.app_id {
                    return Some(id);
                }
            }
        }
    }

    // 4. Fallback: scan GamesConfig/*.json for any entry whose title/folder matches the game folder name
    let folder_name = game_root
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let games_config_dir = heroic_root.join("GamesConfig");
    if !folder_name.is_empty() && games_config_dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&games_config_dir) {
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if stem.eq_ignore_ascii_case(&folder_name) {
                    return Some(stem.to_string());
                }
                if let Ok(raw) = std::fs::read_to_string(&path) {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        let section = val.get(stem).unwrap_or(&val);
                        if let Some(prefix_str) =
                            section.get("winePrefix").and_then(|v| v.as_str())
                        {
                            let prefix_folder = Path::new(prefix_str)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .map(|s| s.to_ascii_lowercase())
                                .unwrap_or_default();
                            if !prefix_folder.is_empty() && prefix_folder == folder_name {
                                return Some(stem.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

#[cfg(any(target_os = "linux", test))]
pub fn check_heroic_nvapi_in_root(heroic_root: &Path, game_root: &Path) -> Option<HeroicNvapiCheck> {
    let app_name = find_heroic_app_name_in_root(heroic_root, game_root)?;

    // Read global defaultSettings from Heroic's config.json (read-only)
    let default_settings = std::fs::read_to_string(heroic_root.join("config.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| v.get("defaultSettings").cloned());

    // Read per-game GamesConfig/<app_name>.json (read-only)
    let game_cfg_path = heroic_root
        .join("GamesConfig")
        .join(format!("{app_name}.json"));
    let game_section = std::fs::read_to_string(&game_cfg_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .map(|val| val.get(&app_name).cloned().unwrap_or(val));

    let auto_install_nvapi = game_section
        .as_ref()
        .and_then(|s| s.get("autoInstallDxvkNvapi"))
        .and_then(|v| v.as_bool())
        .or_else(|| {
            default_settings
                .as_ref()
                .and_then(|s| s.get("autoInstallDxvkNvapi"))
                .and_then(|v| v.as_bool())
        })
        .unwrap_or(false);

    let wine_prefix_str = game_section
        .as_ref()
        .and_then(|s| s.get("winePrefix"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or_else(|| {
            default_settings
                .as_ref()
                .and_then(|s| s.get("winePrefix"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
        });

    let missing_nvapi64_dll = match &wine_prefix_str {
        Some(prefix_raw) => {
            let prefix_path = expand_tilde_path(prefix_raw);
            !has_nvapi64_in_prefix(&prefix_path)
        }
        None => true,
    };

    Some(HeroicNvapiCheck {
        is_heroic_game: true,
        app_name: Some(app_name),
        missing_auto_install_nvapi: !auto_install_nvapi,
        missing_nvapi64_dll,
        wine_prefix: wine_prefix_str,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steam_vdf_and_acf() {
        let vdf = r#"
"libraryfolders"
{
    "0"
    {
        "path"		"C:\\Program Files (x86)\\Steam"
    }
    "1"
    {
        "path"		"D:\\SteamLibrary"
    }
}
"#;
        let libs = parse_steam_library_folders_vdf(vdf);
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[0], PathBuf::from(r"C:\Program Files (x86)\Steam"));
        assert_eq!(libs[1], PathBuf::from(r"D:\SteamLibrary"));

        let acf = r#"
"AppState"
{
    "appid"		"1091500"
    "name"		"Cyberpunk 2077"
    "installdir"		"Cyberpunk 2077"
}
"#;
        let parsed = parse_steam_appmanifest_acf(acf).unwrap();
        assert_eq!(parsed.0, "1091500");
        assert_eq!(parsed.1, "Cyberpunk 2077");
        assert_eq!(parsed.2, "Cyberpunk 2077");
    }

    #[test]
    fn parses_epic_heroic_and_lutris_entries() {
        let epic = r#"{
            "DisplayName": "Alan Wake 2",
            "InstallLocation": "D:\\Games\\AlanWake2",
            "AppName": "AlanWake2App",
            "bIsIncompleteInstall": false
        }"#;
        let g = parse_epic_manifest_item(epic).unwrap();
        assert_eq!(g.name, "Alan Wake 2");
        assert_eq!(g.source, "Epic Games");

        let heroic = r#"{
            "Sugar": {
                "title": "Control",
                "install_path": "/home/user/Games/Heroic/Control",
                "is_dlc": false
            }
        }"#;
        let hg = parse_heroic_legendary_installed(heroic);
        assert_eq!(hg.len(), 1);
        assert_eq!(hg[0].name, "Control");

        let lutris = "game:\n  exe: /games/witcher3/bin/x64/witcher3.exe\n  working_dir: /games/witcher3\n";
        let lg = parse_lutris_game_yml(lutris, "the-witcher-3-1712345678").unwrap();
        assert_eq!(lg.name, "The Witcher 3");
        assert_eq!(lg.install_dir, PathBuf::from("/games/witcher3"));
    }

    #[test]
    fn heroic_nvapi_readonly_check_detects_missing_and_present() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("optideck_heroic_check_{nanos}"));
        let heroic = root.join("heroic");
        let game_dir = root.join("Games").join("Resonance");
        let prefix = root.join("Prefixes").join("Resonance");
        let sys32 = prefix.join("drive_c").join("windows").join("system32");

        std::fs::create_dir_all(heroic.join("sideload_apps")).unwrap();
        std::fs::create_dir_all(heroic.join("GamesConfig")).unwrap();
        std::fs::create_dir_all(&game_dir).unwrap();
        std::fs::create_dir_all(&sys32).unwrap();

        let sideload_json = serde_json::json!({
            "games": [{
                "app_name": "res123",
                "title": "Resonance",
                "folder_name": game_dir.to_string_lossy()
            }]
        });
        std::fs::write(
            heroic.join("sideload_apps").join("library.json"),
            sideload_json.to_string(),
        )
        .unwrap();

        // Case 1: missing autoInstallDxvkNvapi & missing nvapi64.dll
        let cfg_missing = serde_json::json!({
            "res123": {
                "autoInstallDxvkNvapi": false,
                "winePrefix": prefix.to_string_lossy()
            }
        });
        std::fs::write(
            heroic.join("GamesConfig").join("res123.json"),
            cfg_missing.to_string(),
        )
        .unwrap();

        let check1 = check_heroic_nvapi_in_root(&heroic, &game_dir).unwrap();
        assert!(check1.is_heroic_game);
        assert!(check1.missing_auto_install_nvapi);
        assert!(check1.missing_nvapi64_dll);

        // Case 2: enabled autoInstallDxvkNvapi & nvapi64.dll present
        let cfg_ok = serde_json::json!({
            "res123": {
                "autoInstallDxvkNvapi": true,
                "winePrefix": prefix.to_string_lossy()
            }
        });
        std::fs::write(
            heroic.join("GamesConfig").join("res123.json"),
            cfg_ok.to_string(),
        )
        .unwrap();
        std::fs::write(sys32.join("nvapi64.dll"), b"FAKE_NVAPI").unwrap();

        let check2 = check_heroic_nvapi_in_root(&heroic, &game_dir).unwrap();
        assert!(check2.is_heroic_game);
        assert!(!check2.missing_auto_install_nvapi);
        assert!(!check2.missing_nvapi64_dll);

        let _ = std::fs::remove_dir_all(&root);
    }
}
