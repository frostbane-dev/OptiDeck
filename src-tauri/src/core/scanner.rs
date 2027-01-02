use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thiserror::Error;
use walkdir::WalkDir;

pub const MANIFEST_FILENAME: &str = "_opti_manifest.json";
pub const BACKUP_DIR_NAME: &str = "_opti_backup";

/// Orden de prioridad de proxy DLLs soportados por OptiScaler.
/// `dxgi.dll` es el estándar por compatibilidad, pero si ya existe (ej. ReShade),
/// se recomienda el siguiente proxy seguro libre (`winmm.dll`, `version.dll`, etc.).
pub const PROXY_DLL_CANDIDATES: &[&str] = &[
    "dxgi.dll",
    "winmm.dll",
    "version.dll",
    "dbghelp.dll",
    "wininet.dll",
    "winhttp.dll",
];

/// Archivos DLL/mod relevantes que escaneamos de forma case-insensitive.
const TRACKED_GAME_FILES: &[&str] = &[
    "dxgi.dll",
    "winmm.dll",
    "version.dll",
    "nvngx_dlss.dll",
    "nvngx_dlssg.dll",
    "libxess.dll",
    "libxess_fg.dll",
    "dbghelp.dll",
    "d3d12.dll",
    "reshade.ini",
    "optiscaler.dll",
    "optiscaler.ini",
    MANIFEST_FILENAME,
];

/// Palabras clave en el nombre del `.exe` que indican ejecutables auxiliares (no el binario principal del juego).
const IGNORED_EXE_KEYWORDS: &[&str] = &[
    "unins",
    "uninstall",
    "crashreport",
    "crashhandler",
    "crashpad",
    "prereq",
    "redist",
    "vcredist",
    "dxsetup",
    "dotnet",
    "easyanticheat",
    "battleye",
    "cefsubprocess",
    "webhelper",
    "updater",
    "benchmark_tool",
    "unitycrashhandler",
    "ue4prereq",
    "ueprereq",
    "launcher",
    "bootstrap",
    "activation",
    "cleanup",
    "setup",
];

#[derive(Debug, Error)]
pub enum ScannerError {
    #[error("La carpeta del juego no existe o no es un directorio válido: '{0}'")]
    InvalidGameDirectory(PathBuf),

    #[error("No se encontró ningún ejecutable (.exe) de juego en '{0}'")]
    NoExecutableFound(PathBuf),

    #[error("Error de E/S escaneando '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Candidato de ejecutable `.exe` encontrado en el árbol del juego.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutableCandidate {
    pub exe_path: PathBuf,
    pub exe_dir: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub is_unreal_win64: bool,
    pub score: i64,
}

/// Estado de archivos clave detectados en la carpeta del ejecutable (búsqueda case-insensitive).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedFiles {
    pub dxgi_dll: Option<PathBuf>,
    pub winmm_dll: Option<PathBuf>,
    pub version_dll: Option<PathBuf>,
    pub nvngx_dlss_dll: Option<PathBuf>,
    pub nvngx_dlssg_dll: Option<PathBuf>,
    pub libxess_dll: Option<PathBuf>,
    pub libxess_fg_dll: Option<PathBuf>,
    pub existing_manifest: Option<PathBuf>,
    pub reshade_detected: bool,
    /// Mapa completo (nombre en minúsculas -> ruta real en disco con casing original).
    pub all_matched_files: HashMap<String, PathBuf>,
}

/// Recomendación de proxy DLL seguro para no sobreescribir mods preexistentes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyRecommendation {
    pub recommended_proxy: String,
    pub reason: String,
    pub conflicting_proxies: Vec<String>,
    pub available_safe_proxies: Vec<String>,
}

/// Resultado completo del escaneo de una carpeta de juego.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameScanReport {
    pub game_root: PathBuf,
    pub primary_exe: ExecutableCandidate,
    pub target_install_dir: PathBuf,
    pub other_exe_candidates: Vec<ExecutableCandidate>,
    pub detected_files: DetectedFiles,
    pub proxy_recommendation: ProxyRecommendation,
    pub is_unreal_engine_layout: bool,
    pub has_existing_opti_install: bool,
    #[serde(default)]
    pub detected_anticheat: Vec<String>,
}

/// Escanea recursivamente la carpeta raíz de un juego (Windows 11 o Linux/Proton ext4/btrfs),
/// localiza el `.exe` principal (incluyendo layouts `Binaries/Win64` de Unreal Engine),
/// detecta DLLs/manifiestos existentes con comparaciones case-insensitive y recomienda el proxy DLL seguro.
pub fn scan_game_directory(game_root: &Path) -> Result<GameScanReport, ScannerError> {
    if !game_root.exists() || !game_root.is_dir() {
        return Err(ScannerError::InvalidGameDirectory(game_root.to_path_buf()));
    }

    let mut candidates = find_executable_candidates(game_root);
    if candidates.is_empty() {
        return Err(ScannerError::NoExecutableFound(game_root.to_path_buf()));
    }

    // Ordenar de mayor a menor puntuación (y desempatar por tamaño descendente)
    candidates.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
    });

    let primary_exe = candidates.remove(0);
    let target_install_dir = primary_exe.exe_dir.clone();
    let is_unreal_engine_layout = primary_exe.is_unreal_win64;

    // Detectar archivos clave en la carpeta del ejecutable (y también buscar DLLs de upscalers
    // como nvngx_dlss.dll / libxess.dll en subcarpetas cercanas si no están junto al .exe).
    let detected_files = detect_files_case_insensitive(&target_install_dir, game_root)?;
    let has_existing_opti_install = detected_files.existing_manifest.is_some();
    let proxy_recommendation = compute_safe_proxy_recommendation(&detected_files);
    let detected_anticheat = detect_anticheat(game_root);

    Ok(GameScanReport {
        game_root: game_root.to_path_buf(),
        primary_exe,
        target_install_dir,
        other_exe_candidates: candidates,
        detected_files,
        proxy_recommendation,
        is_unreal_engine_layout,
        has_existing_opti_install,
        detected_anticheat,
    })
}

/// Busca recursivamente archivos `.exe` puntuando heurísticamente cuál es el binario principal.
fn find_executable_candidates(game_root: &Path) -> Vec<ExecutableCandidate> {
    let mut candidates = Vec::new();

    for entry in WalkDir::new(game_root)
        .max_depth(6)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }

        let path = entry.path();
        let file_name = match path.file_name().and_then(|n| n.to_str()) {
            Some(name) => name,
            None => continue,
        };

        let lower_name = file_name.to_ascii_lowercase();
        if !lower_name.ends_with(".exe") {
            continue;
        }

        // Ignorar archivos dentro de nuestra propia carpeta de backup si existiera
        if path_contains_segment_ci(path, BACKUP_DIR_NAME) {
            continue;
        }

        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let rel_path = path.strip_prefix(game_root).unwrap_or(path);
        let is_unreal_win64 = is_unreal_win64_path(rel_path);
        let score = score_executable(rel_path, &lower_name, size_bytes, is_unreal_win64);

        if let Some(parent) = path.parent() {
            candidates.push(ExecutableCandidate {
                exe_path: path.to_path_buf(),
                exe_dir: parent.to_path_buf(),
                file_name: file_name.to_string(),
                size_bytes,
                is_unreal_win64,
                score,
            });
        }
    }

    candidates
}

/// Heurística para identificar el `.exe` real del juego frente a launchers/redistributables/crash handlers.
fn score_executable(
    rel_path: &Path,
    lower_name: &str,
    size_bytes: u64,
    is_unreal_win64: bool,
) -> i64 {
    let mut score: i64 = 0;

    // Penalización fuerte para utilidades auxiliares
    if IGNORED_EXE_KEYWORDS
        .iter()
        .any(|kw| lower_name.contains(kw))
    {
        score -= 1000;
    }

    // Penalizar carpetas típicas de redistributables o herramientas del motor
    let rel_lower_segments: Vec<String> = rel_path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
        .collect();

    if rel_lower_segments.iter().any(|s| {
        matches!(
            s.as_str(),
            "_commonredist" | "redist" | "directx" | "vcredist" | "support" | "tools" | "easyanticheat"
        )
    }) {
        score -= 900;
    }

    // Fuerte bonificación para estructura Unreal Engine (`<Game>/Binaries/Win64/*-Win64-Shipping.exe`)
    if is_unreal_win64 {
        score += 450;
    }
    if lower_name.ends_with("-win64-shipping.exe") || lower_name.ends_with("-shipping.exe") {
        score += 500;
    }

    // Bonificación para carpetas típicas de binarios de juegos (Cyberpunk `bin/x64`, RE Engine, etc.)
    if rel_lower_segments
        .iter()
        .any(|s| matches!(s.as_str(), "x64" | "win64" | "bin"))
    {
        score += 120;
    }

    // Penalizar binarios ubicados dentro de `Engine/Binaries/...` en Unreal (suelen ser herramientas del motor)
    if rel_lower_segments.first().map(|s| s.as_str()) == Some("engine") {
        score -= 400;
    }

    // Los ejecutables principales de juegos modernos suelen pesar decenas de MB
    let size_mb = (size_bytes / (1024 * 1024)) as i64;
    score += size_mb.min(300);

    // Leve preferencia por menor profundidad si empatan otros criterios
    let depth = rel_lower_segments.len() as i64;
    score -= depth * 10;

    score
}

/// Detecta si una ruta relativa contiene la secuencia `Binaries/Win64` (case-insensitive).
fn is_unreal_win64_path(rel_path: &Path) -> bool {
    let segments: Vec<String> = rel_path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
        .collect();

    segments
        .windows(2)
        .any(|w| w[0] == "binaries" && (w[1] == "win64" || w[1] == "wingdk"))
}

/// Comprueba de forma case-insensitive si una ruta contiene un segmento específico.
pub fn path_contains_segment_ci(path: &Path, segment: &str) -> bool {
    let target = segment.to_ascii_lowercase();
    path.components()
        .any(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase() == target)
}

/// Busca un archivo por nombre de forma case-insensitive dentro de un directorio concreto (`dir`).
/// Esencial en Linux (`ext4`/`btrfs`), donde `DXGI.dll` y `dxgi.dll` pueden coexistir o diferir en mayúsculas.
pub fn find_file_in_dir_case_insensitive(
    dir: &Path,
    target_filename: &str,
) -> Result<Option<PathBuf>, std::io::Error> {
    if !dir.exists() || !dir.is_dir() {
        return Ok(None);
    }

    let target_lower = target_filename.to_ascii_lowercase();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_string_lossy().to_ascii_lowercase() == target_lower {
            return Ok(Some(entry.path()));
        }
    }

    Ok(None)
}

/// Escanea el directorio del ejecutable (`target_dir`) con comparaciones `to_ascii_lowercase()`
/// para detectar proxies, DLLs de upscalers, ReShade o `_opti_manifest.json`.
/// Si `nvngx_dlss.dll`, `nvngx_dlssg.dll` o `libxess.dll` no están junto al `.exe`, también revisa
/// subcarpetas del juego (como plugins de Unreal Engine `Engine/Plugins/...`).
fn detect_files_case_insensitive(
    target_dir: &Path,
    game_root: &Path,
) -> Result<DetectedFiles, ScannerError> {
    let mut matched: HashMap<String, PathBuf> = HashMap::new();
    let mut reshade_detected = false;

    // 1. Escaneo directo en la carpeta del ejecutable (proxies y manifiesto viven aquí)
    let read_dir = std::fs::read_dir(target_dir).map_err(|source| ScannerError::Io {
        path: target_dir.to_path_buf(),
        source,
    })?;

    for entry_res in read_dir {
        let entry = entry_res.map_err(|source| ScannerError::Io {
            path: target_dir.to_path_buf(),
            source,
        })?;
        let file_name_lower = entry.file_name().to_string_lossy().to_ascii_lowercase();

        const KNOWN_RESHADE_ENTRIES: &[&str] = &[
            "reshade.ini",
            "reshade.log",
            "reshade-shaders",
            "reshade64.dll",
            "reshade32.dll",
            "reshadepreset.ini",
        ];
        if KNOWN_RESHADE_ENTRIES.contains(&file_name_lower.as_str()) {
            reshade_detected = true;
        }

        if TRACKED_GAME_FILES.contains(&file_name_lower.as_str()) {
            matched.insert(file_name_lower, entry.path());
        }
    }

    // 2. Búsqueda secundaria en el árbol del juego solo para librerías de upscaler
    //    que algunos motores (ej. Unreal Engine) alojan en Plugins/ThirdParty.
    let deep_upscaler_dlls = ["nvngx_dlss.dll", "nvngx_dlssg.dll", "libxess.dll", "libxess_fg.dll"];
    let missing_any_upscaler = deep_upscaler_dlls
        .iter()
        .any(|dll| !matched.contains_key(*dll));

    if missing_any_upscaler {
        for entry in WalkDir::new(game_root)
            .max_depth(8)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            if path_contains_segment_ci(entry.path(), BACKUP_DIR_NAME) {
                continue;
            }
            let lower = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if deep_upscaler_dlls.contains(&lower.as_str()) && !matched.contains_key(&lower) {
                matched.insert(lower, entry.path().to_path_buf());
            }
        }
    }

    Ok(DetectedFiles {
        dxgi_dll: matched.get("dxgi.dll").cloned(),
        winmm_dll: matched.get("winmm.dll").cloned(),
        version_dll: matched.get("version.dll").cloned(),
        nvngx_dlss_dll: matched.get("nvngx_dlss.dll").cloned(),
        nvngx_dlssg_dll: matched.get("nvngx_dlssg.dll").cloned(),
        libxess_dll: matched.get("libxess.dll").cloned(),
        libxess_fg_dll: matched.get("libxess_fg.dll").cloned(),
        existing_manifest: matched.get(MANIFEST_FILENAME).cloned(),
        reshade_detected,
        all_matched_files: matched,
    })
}

/// Inspecciona la carpeta del juego en busca de indicadores conocidos de sistemas Anti-Cheat
/// (EasyAntiCheat, BattlEye, Riot Vanguard, RICOCHET, EA AntiCheat, GameGuard, XIGNCODE3, etc.).
pub fn detect_anticheat(game_root: &Path) -> Vec<String> {
    let mut found: std::collections::BTreeSet<&'static str> = std::collections::BTreeSet::new();

    for entry in WalkDir::new(game_root)
        .max_depth(6)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if path_contains_segment_ci(entry.path(), BACKUP_DIR_NAME) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let is_dir = entry.file_type().is_dir();

        if name.contains("easyanticheat") || (!is_dir && name == "start_protected_game.exe") {
            found.insert("EasyAntiCheat");
        }
        if name.contains("battleye")
            || (!is_dir
                && matches!(
                    name.as_str(),
                    "beclient.dll"
                        | "beclient_x64.dll"
                        | "beservice.exe"
                        | "beservice_x64.exe"
                        | "bedaisy.sys"
                ))
        {
            found.insert("BattlEye");
        }
        if (!is_dir && matches!(name.as_str(), "vgk.sys" | "vgc.exe" | "vgtray.exe"))
            || (is_dir && (name == "vanguard" || name == "riot vanguard"))
        {
            found.insert("Riot Vanguard");
        }
        if name.contains("ricochet") || (!is_dir && name == "randgrid.sys") {
            found.insert("RICOCHET Anti-Cheat");
        }
        if name.contains("eaanticheat") {
            found.insert("EA AntiCheat");
        }
        if name.contains("gameguard")
            || (!is_dir
                && matches!(
                    name.as_str(),
                    "npggnt.des" | "gamemon.des" | "gamemon64.des"
                ))
        {
            found.insert("nProtect GameGuard");
        }
        if name.contains("xigncode") || (!is_dir && matches!(name.as_str(), "x3.xem" | "xxd-0.xem"))
        {
            found.insert("XIGNCODE3");
        }
        if name.contains("denuvo-anti-cheat") || name.contains("denuvo_anti_cheat") {
            found.insert("Denuvo Anti-Cheat");
        }
        if !is_dir && matches!(name.as_str(), "faceit.sys" | "faceitclient.exe") {
            found.insert("FACEIT Anti-Cheat");
        }
    }

    found.into_iter().map(str::to_string).collect()
}

/// Elige el proxy DLL más seguro que NO colisione con archivos ya presentes en el directorio del ejecutable.
fn compute_safe_proxy_recommendation(detected: &DetectedFiles) -> ProxyRecommendation {
    let mut conflicting = Vec::new();
    let mut available = Vec::new();

    for &proxy in PROXY_DLL_CANDIDATES {
        if detected.all_matched_files.contains_key(proxy) {
            conflicting.push(proxy.to_string());
        } else {
            available.push(proxy.to_string());
        }
    }

    let recommended_proxy = available
        .first()
        .cloned()
        .unwrap_or_else(|| "winmm.dll".to_string());

    let reason = if conflicting.is_empty() {
        format!(
            "No se detectaron conflictos de proxy DLL; '{recommended_proxy}' ofrece la mayor compatibilidad con OptiScaler."
        )
    } else if detected.dxgi_dll.is_some() && detected.reshade_detected {
        format!(
            "Se detectó ReShade junto a 'dxgi.dll'. Se recomienda '{recommended_proxy}' para cargar OptiScaler sin sobrescribir ReShade."
        )
    } else {
        format!(
            "Se detectaron proxies preexistentes ({}). Se recomienda '{recommended_proxy}' para evitar pisar otros mods.",
            conflicting.join(", ")
        )
    };

    ProxyRecommendation {
        recommended_proxy,
        reason,
        conflicting_proxies: conflicting,
        available_safe_proxies: available,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_unreal_win64_exe_and_recommends_safe_proxy_with_mixed_case() {
        let tmp = std::env::temp_dir().join("optimanager_test_scanner_ue5");
        let _ = std::fs::remove_dir_all(&tmp);

        let win64 = tmp.join("MyGame").join("Binaries").join("Win64");
        std::fs::create_dir_all(&win64).unwrap();
        std::fs::write(tmp.join("GameLauncher.exe"), vec![0u8; 1024]).unwrap();
        std::fs::write(win64.join("MyGame-Win64-Shipping.exe"), vec![0u8; 4096]).unwrap();
        // Simula archivo en mayúsculas típico de mods en ext4/btrfs
        std::fs::write(win64.join("DXGI.DLL"), b"reshade").unwrap();
        std::fs::write(win64.join("ReShade.ini"), b"[GENERAL]").unwrap();
        std::fs::write(win64.join("NVNGX_DLSS.dll"), b"dlss").unwrap();

        let report = scan_game_directory(&tmp).expect("scan must succeed");
        assert!(report.is_unreal_engine_layout);
        assert_eq!(report.primary_exe.file_name, "MyGame-Win64-Shipping.exe");
        assert!(report.detected_files.dxgi_dll.is_some());
        assert!(report.detected_files.nvngx_dlss_dll.is_some());
        assert!(report.detected_files.reshade_detected);
        assert_eq!(report.proxy_recommendation.recommended_proxy, "winmm.dll");
        assert!(report.detected_anticheat.is_empty());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn detects_known_anticheat_indicators_in_game_folder() {
        let tmp = std::env::temp_dir().join("optimanager_test_scanner_anticheat");
        let _ = std::fs::remove_dir_all(&tmp);

        std::fs::create_dir_all(tmp.join("EasyAntiCheat")).unwrap();
        std::fs::create_dir_all(tmp.join("BattlEye")).unwrap();
        std::fs::write(tmp.join("Game.exe"), vec![0u8; 2048]).unwrap();
        std::fs::write(tmp.join("EasyAntiCheat").join("EasyAntiCheat_EOS.exe"), b"eac").unwrap();
        std::fs::write(tmp.join("BattlEye").join("BEClient_x64.dll"), b"be").unwrap();
        std::fs::write(tmp.join("vgk.sys"), b"vanguard").unwrap();
        std::fs::write(tmp.join("randgrid.sys"), b"ricochet").unwrap();
        std::fs::write(tmp.join("EAAntiCheat.GameServiceLauncher.exe"), b"ea").unwrap();

        let report = scan_game_directory(&tmp).expect("scan must succeed");
        assert!(report.detected_anticheat.contains(&"EasyAntiCheat".to_string()));
        assert!(report.detected_anticheat.contains(&"BattlEye".to_string()));
        assert!(report.detected_anticheat.contains(&"Riot Vanguard".to_string()));
        assert!(report.detected_anticheat.contains(&"RICOCHET Anti-Cheat".to_string()));
        assert!(report.detected_anticheat.contains(&"EA AntiCheat".to_string()));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
