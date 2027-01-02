use crate::commands::catalog_cmds::AppState;
use crate::commands::extras_cmds::resolve_game_dll_overrides;
use crate::commands::log::{emit_log, emit_log_i18n};
use crate::core::downloader::CacheManifest;
use crate::core::installer::{
    export_portable_pack_files, extract_cached_archive, install_bundle,
    install_bundle_with_progress, read_manifest, uninstall_bundle, uninstall_bundle_with_progress,
    BundleFilePayload, BundleFileSpec, InstallBundleRequest, InstallResult, InstalledComponentInfo,
    PortableExportResult, UninstallResult,
};
use crate::core::library_scanner::{
    check_heroic_nvapi_readonly, scan_installed_libraries, DiscoveredGame, HeroicNvapiCheck,
};
use crate::core::paths::{sanitize_path_segment, AppPaths};
use crate::core::profiles::{
    format_heroic_env_vars, format_steam_launch_options, format_wine_dll_overrides,
    generate_optiscaler_profile, list_available_profiles, GeneratedProfile, OptiProfileKind,
    ProfileDescriptor, ProfileRenderRequest,
};
use crate::core::scanner::{
    find_file_in_dir_case_insensitive, scan_game_directory, ExecutableCandidate, GameScanReport,
    BACKUP_DIR_NAME, MANIFEST_FILENAME, PROXY_DLL_CANDIDATES,
};
use crate::core::sources::{ComponentCategory, ComponentSource, SourcesCatalog};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use walkdir::WalkDir;

#[derive(Debug, Serialize)]
pub struct InstalledSummary {
    pub bundle_version: String,
    pub preset_name: String,
    pub proxy_dll: String,
    pub optiscaler_version: Option<String>,
    pub files_count: usize,
    pub component_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct GameStatus {
    pub report: GameScanReport,
    pub installed: Option<InstalledSummary>,
    pub all_proxies: Vec<String>,
    pub custom_exe_selected: bool,
    pub is_linux: bool,
    pub heroic_nvapi_check: Option<HeroicNvapiCheck>,
}

fn normalize_game_root(p: PathBuf) -> PathBuf {
    if p.is_file() {
        p.parent().map(Path::to_path_buf).unwrap_or(p)
    } else {
        p
    }
}

fn normalize_game_root_key(game_root: &Path) -> String {
    game_root
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

fn load_game_exe_overrides_from(file: &Path) -> HashMap<String, PathBuf> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|raw| serde_json::from_str::<HashMap<String, PathBuf>>(&raw).ok())
        .unwrap_or_default()
}

fn save_game_exe_overrides_to(file: &Path, map: &HashMap<String, PathBuf>) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
    std::fs::write(file, json.as_bytes()).map_err(|e| e.to_string())
}

fn is_path_inside_root(candidate: &Path, root: &Path) -> bool {
    if let (Ok(canon_cand), Ok(canon_root)) =
        (std::fs::canonicalize(candidate), std::fs::canonicalize(root))
    {
        return canon_cand.starts_with(&canon_root);
    }
    let cand_norm = normalize_game_root_key(candidate);
    let root_norm = normalize_game_root_key(root);
    cand_norm == root_norm || cand_norm.starts_with(&format!("{root_norm}/"))
}

fn set_game_exe_override_in(
    overrides_file: &Path,
    game_root: &Path,
    exe_path: Option<&Path>,
) -> Result<Option<PathBuf>, String> {
    let root = normalize_game_root(game_root.to_path_buf());
    let key = normalize_game_root_key(&root);
    let mut map = load_game_exe_overrides_from(overrides_file);

    match exe_path {
        Some(exe) => {
            if !exe.is_file() {
                return Err(format!(
                    "No se encontró el ejecutable seleccionado: '{}'.",
                    exe.display()
                ));
            }
            let is_exe = exe
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false);
            if !is_exe {
                return Err("El archivo seleccionado debe ser un ejecutable (.exe).".to_string());
            }
            if !is_path_inside_root(exe, &root) {
                return Err(
                    "El ejecutable elegido debe estar dentro de la carpeta del juego.".to_string(),
                );
            }
            let chosen = exe.to_path_buf();
            map.insert(key, chosen.clone());
            save_game_exe_overrides_to(overrides_file, &map)?;
            Ok(Some(chosen))
        }
        None => {
            map.remove(&key);
            save_game_exe_overrides_to(overrides_file, &map)?;
            Ok(None)
        }
    }
}

fn apply_exe_override_to_report(report: &mut GameScanReport, overrides_file: &Path) -> bool {
    let key = normalize_game_root_key(&report.game_root);
    let map = load_game_exe_overrides_from(overrides_file);
    let Some(override_path) = map.get(&key) else {
        return false;
    };
    if !override_path.is_file() || !is_path_inside_root(override_path, &report.game_root) {
        return false;
    }
    let Some(file_name) = override_path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let exe_dir = override_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| report.game_root.clone());
    let size_bytes = std::fs::metadata(override_path).map(|m| m.len()).unwrap_or(0);

    report.primary_exe = ExecutableCandidate {
        exe_path: override_path.clone(),
        exe_dir,
        file_name: file_name.to_string(),
        size_bytes,
        is_unreal_win64: report.primary_exe.is_unreal_win64,
        score: report.primary_exe.score,
    };
    true
}

#[tauri::command]
pub fn set_game_exe_override(
    app: AppHandle,
    game_root: PathBuf,
    exe_path: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let saved = set_game_exe_override_in(
        &paths.game_exe_overrides_file,
        &game_root,
        exe_path.as_deref(),
    )?;
    match &saved {
        Some(path) => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.display().to_string());
            emit_log_i18n(
                &app,
                "success",
                "game_exe_override_set",
                serde_json::json!({ "exe": name }),
                format!("Ejecutable principal actualizado a {name}"),
            );
        }
        None => {
            emit_log_i18n(
                &app,
                "info",
                "game_exe_override_reset",
                serde_json::json!({}),
                "Ejecutable principal restablecido a detección automática",
            );
        }
    }
    Ok(saved)
}

#[tauri::command]
pub fn scan_game(game_root: PathBuf) -> Result<GameScanReport, String> {
    scan_game_directory(&game_root).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_available_profiles() -> Vec<ProfileDescriptor> {
    list_available_profiles()
}

#[tauri::command]
pub fn generate_profile_config(request: ProfileRenderRequest) -> GeneratedProfile {
    generate_optiscaler_profile(&request)
}

#[tauri::command]
pub fn install_game_bundle(request: InstallBundleRequest) -> Result<InstallResult, String> {
    install_bundle(&request).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn uninstall_game_bundle(target_dir: PathBuf) -> Result<UninstallResult, String> {
    uninstall_bundle(&target_dir).map_err(|e| e.to_string())
}

#[derive(Debug, Serialize)]
pub struct EnvVarPair {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Serialize)]
pub struct LaunchOptionsPayload {
    pub is_linux: bool,
    pub command: String,
    pub steam_command: String,
    pub heroic_env_vars: Vec<EnvVarPair>,
}

/// Devuelve `WINEDLLOVERRIDES="<proxy>=n,b" %command%`, opciones completas de Steam y variables de Heroic.
#[tauri::command]
pub fn get_launch_options(proxy_dll: String) -> LaunchOptionsPayload {
    let heroic_env_vars = format_heroic_env_vars(&proxy_dll)
        .into_iter()
        .map(|(key, value)| EnvVarPair { key, value })
        .collect();
    LaunchOptionsPayload {
        is_linux: cfg!(target_os = "linux"),
        command: format_wine_dll_overrides(&proxy_dll),
        steam_command: format_steam_launch_options(&proxy_dll),
        heroic_env_vars,
    }
}

#[tauri::command]
pub async fn get_game_status(game_root: PathBuf) -> Result<GameStatus, String> {
    tokio::task::spawn_blocking(move || {
        let root = normalize_game_root(game_root);
        let mut report = scan_game_directory(&root).map_err(|e| e.to_string())?;
        let custom_exe_selected = AppPaths::resolve()
            .map(|p| apply_exe_override_to_report(&mut report, &p.game_exe_overrides_file))
            .unwrap_or(false);
        let installed = read_manifest(&report.target_install_dir)
            .ok()
            .flatten()
            .map(|m| InstalledSummary {
                optiscaler_version: m
                    .components
                    .iter()
                    .find(|c| c.component_id == "optiscaler")
                    .map(|c| c.version_tag.clone())
                    .or_else(|| Some(m.bundle_version.clone())),
                component_ids: m.components.iter().map(|c| c.component_id.clone()).collect(),
                bundle_version: m.bundle_version,
                preset_name: m.preset_name,
                proxy_dll: m.proxy_dll,
                files_count: m.files.len(),
            });
        let heroic_nvapi_check = check_heroic_nvapi_readonly(&report.game_root);
        Ok(GameStatus {
            report,
            installed,
            all_proxies: PROXY_DLL_CANDIDATES.iter().map(|s| s.to_string()).collect(),
            custom_exe_selected,
            is_linux: cfg!(target_os = "linux"),
            heroic_nvapi_check,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Si todos los ficheros comparten una única carpeta raíz, la devuelve para poder quitarla.
fn single_root(rels: &[PathBuf]) -> Option<OsString> {
    let mut root: Option<OsString> = None;
    for r in rels {
        let mut comps = r.components();
        let first = comps.next()?;
        comps.next()?;
        let name = first.as_os_str().to_os_string();
        match &root {
            None => root = Some(name),
            Some(x) if *x == name => {}
            _ => return None,
        }
    }
    root
}

/// Extrae un paquete cacheado (zip/7z), copia un directorio importado local o un archivo suelto a `stage`.
fn stage_package(cached_path: &Path, stage: &Path) -> Result<Vec<PathBuf>, String> {
    if cached_path.is_dir() {
        let mut files = Vec::new();
        for entry in WalkDir::new(cached_path).into_iter().filter_map(Result::ok) {
            if entry.file_type().is_file() {
                let rel = entry.path().strip_prefix(cached_path).map_err(|e| e.to_string())?;
                let dest = stage.join(rel);
                if let Some(p) = dest.parent() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                std::fs::copy(entry.path(), &dest).map_err(|e| e.to_string())?;
                files.push(dest);
            }
        }
        return Ok(files);
    }

    let ext = cached_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "zip" || ext == "7z" {
        extract_cached_archive(cached_path, stage).map_err(|e| e.to_string())
    } else {
        std::fs::create_dir_all(stage).map_err(|e| e.to_string())?;
        let name = cached_path.file_name().ok_or("nombre de archivo inválido")?;
        let dest = stage.join(name);
        std::fs::copy(cached_path, &dest).map_err(|e| e.to_string())?;
        Ok(vec![dest])
    }
}

#[tauri::command]
pub async fn install_to_game(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    game_root: PathBuf,
    preset_id: String,
    proxy_dll: String,
    selected_component_ids: Option<Vec<String>>,
) -> Result<InstallResult, String> {
    if !PROXY_DLL_CANDIDATES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(proxy_dll.trim()))
    {
        return Err(format!("Proxy DLL no soportado: '{proxy_dll}'"));
    }

    let custom = state.custom_sources_path.lock().await.clone();
    let (catalog, _) = SourcesCatalog::load_merged(custom)
        .await
        .map_err(|e| e.to_string())?;
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let cache = CacheManifest::load_or_default(&paths.cache_manifest_file)
        .await
        .map_err(|e| e.to_string())?;

    // Usar exactamente la selección del usuario si se especificó; si no, resolver el preset.
    let components: Vec<ComponentSource> = if let Some(ids) = selected_component_ids {
        let wanted: HashSet<String> = ids.into_iter().map(|s| s.to_ascii_lowercase()).collect();
        catalog
            .components
            .iter()
            .filter(|c| c.enabled && wanted.contains(&c.id.to_ascii_lowercase()))
            .cloned()
            .collect()
    } else {
        catalog
            .resolve_preset(&preset_id)
            .map_err(|e| e.to_string())?
            .into_iter()
            .cloned()
            .collect()
    };

    if components.is_empty() {
        return Err("No hay ningún componente seleccionado para instalar.".to_string());
    }

    let preset_name = catalog
        .presets
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(&preset_id) || p.name.eq_ignore_ascii_case(&preset_id))
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "Personalizado".to_string());

    let has_fg_selected = components
        .iter()
        .any(|c| c.category == ComponentCategory::FrameGeneration);
    let profile_kind = if has_fg_selected {
        OptiProfileKind::MaxPerformanceFg
    } else {
        OptiProfileKind::BalancedQuality
    };

    tokio::task::spawn_blocking(move || -> Result<InstallResult, String> {
        let log = |level: &str, msg: String| emit_log(&app, level, msg);
        let root = normalize_game_root(game_root);
        let mut scan = scan_game_directory(&root).map_err(|e| e.to_string())?;
        apply_exe_override_to_report(&mut scan, &paths.game_exe_overrides_file);
        let target_dir = scan.target_install_dir.clone();
        log(
            "info",
            format!(
                "Juego: {} → {} ({} componentes seleccionados)",
                scan.primary_exe.file_name,
                target_dir.display(),
                components.len()
            ),
        );

        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let staging_root = paths.cache_dir.join("staging").join(format!("install-{ts}"));

        let result = (|| -> Result<InstallResult, String> {
            let mut files: Vec<BundleFileSpec> = Vec::new();
            let mut seen: HashSet<String> = HashSet::new();
            let mut infos: Vec<InstalledComponentInfo> = Vec::new();
            let mut core_version: Option<String> = None;
            let custom_opti_dll = AppPaths::load_settings()
                .custom_optiscaler_dll
                .filter(|p| p.is_file());
            let mut core_dll_added = false;

            for comp in &components {
                let Some(entry) = cache.entries.get(&comp.id) else {
                    log("warn", format!("{} no está en caché/importado; se omite.", comp.name));
                    continue;
                };
                if !entry.local_path.exists() {
                    log("warn", format!("Archivo/carpeta de caché ausente para {}; se omite.", comp.name));
                    continue;
                }
                let stage = staging_root.join(sanitize_path_segment(&comp.id));
                log("info", format!("Preparando {} ({})", comp.name, entry.tag_name));
                let extracted = stage_package(&entry.local_path, &stage)?;

                let rels: Vec<PathBuf> = extracted
                    .iter()
                    .filter_map(|f| f.strip_prefix(&stage).ok().map(Path::to_path_buf))
                    .collect();
                let strip = single_root(&rels);
                let is_core = comp.category == ComponentCategory::UpscalerCore;
                let expected: HashSet<String> = comp
                    .expected_files
                    .iter()
                    .map(|s| s.to_ascii_lowercase())
                    .collect();

                for file in &extracted {
                    let Ok(mut rel) = file.strip_prefix(&stage).map(Path::to_path_buf) else {
                        continue;
                    };
                    if let Some(root_name) = &strip {
                        // Conservar carpeta raíz si ya es `OptiScaler` o `custom` (ej. dlssg-to-xefg)
                        let root_lower = root_name.to_string_lossy().to_ascii_lowercase();
                        if root_lower != "optiscaler" && root_lower != "custom" {
                            if let Ok(r) = rel.strip_prefix(root_name) {
                                rel = r.to_path_buf();
                            }
                        }
                    }
                    let targets = map_component_file_targets(
                        comp,
                        &rel,
                        &expected,
                        Some(proxy_dll.trim()),
                        false,
                    );
                    for target in targets {
                        let key = target.to_string_lossy().to_ascii_lowercase();
                        if !seen.insert(key) {
                            continue;
                        }
                        let is_proxy_target = is_core
                            && target
                                .to_string_lossy()
                                .eq_ignore_ascii_case(proxy_dll.trim());
                        let actual_source = if is_proxy_target {
                            core_dll_added = true;
                            if let Some(custom_path) = &custom_opti_dll {
                                emit_log_i18n(
                                    &app,
                                    "info",
                                    "using_custom_opti",
                                    serde_json::json!({ "proxy": proxy_dll.trim() }),
                                    format!("Usando OptiScaler.dll custom como {}", proxy_dll.trim()),
                                );
                                custom_path.clone()
                            } else {
                                file.clone()
                            }
                        } else {
                            file.clone()
                        };
                        files.push(BundleFileSpec {
                            relative_target_path: target,
                            payload: BundleFilePayload::FilePath {
                                source_path: actual_source,
                            },
                            component_id: Some(comp.id.clone()),
                            component_version: Some(entry.tag_name.clone()),
                        });
                    }
                }

                if is_core {
                    core_version = Some(entry.tag_name.clone());
                }
                infos.push(InstalledComponentInfo {
                    component_id: comp.id.clone(),
                    repo: entry.repo.clone(),
                    version_tag: entry.tag_name.clone(),
                });
            }

            if !core_dll_added {
                if let Some(custom_path) = &custom_opti_dll {
                    emit_log_i18n(
                        &app,
                        "info",
                        "using_custom_opti",
                        serde_json::json!({ "proxy": proxy_dll.trim() }),
                        format!("Usando OptiScaler.dll custom como {}", proxy_dll.trim()),
                    );
                    files.push(BundleFileSpec {
                        relative_target_path: PathBuf::from(proxy_dll.trim()),
                        payload: BundleFilePayload::FilePath {
                            source_path: custom_path.clone(),
                        },
                        component_id: Some("optiscaler".to_string()),
                        component_version: Some("custom".to_string()),
                    });
                    if core_version.is_none() {
                        core_version = Some("custom".to_string());
                        infos.push(InstalledComponentInfo {
                            component_id: "optiscaler".to_string(),
                            repo: "local-custom".to_string(),
                            version_tag: "custom".to_string(),
                        });
                    }
                }
            }

            let core_version = core_version.ok_or_else(|| {
                "OptiScaler no está en caché o no fue seleccionado. Pulsa 'Actualizar caché' primero."
                    .to_string()
            })?;

            let generated = generate_optiscaler_profile(&ProfileRenderRequest {
                profile: profile_kind,
                proxy_dll: proxy_dll.trim().to_string(),
                override_frame_gen: None,
                sharpness: None,
                spoof_dxgi: None,
                overlay_shortcut_key: None,
            });
            let ini_content = if let Some(global_cfg) =
                load_global_ini_config_from(&paths.global_ini_profile_file)
            {
                apply_quick_ini(&generated.ini_content, &global_cfg)
            } else {
                generated.ini_content
            };
            files.push(BundleFileSpec {
                relative_target_path: PathBuf::from(&generated.ini_filename),
                payload: BundleFilePayload::InlineContent {
                    content: ini_content,
                },
                component_id: Some("optiscaler".to_string()),
                component_version: Some(core_version.clone()),
            });

            // Aplicar overrides de versiones de DLLs de upscalers elegidas para este juego (pruebas A/B)
            let dll_overrides = resolve_game_dll_overrides(&paths, &target_dir);
            for (rel_target, vault_path) in dll_overrides {
                let target_key = rel_target
                    .to_string_lossy()
                    .replace('\\', "/")
                    .to_ascii_lowercase();
                if let Some(existing) = files.iter_mut().find(|f| {
                    f.relative_target_path
                        .to_string_lossy()
                        .replace('\\', "/")
                        .to_ascii_lowercase()
                        == target_key
                }) {
                    existing.payload = BundleFilePayload::FilePath {
                        source_path: vault_path,
                    };
                } else {
                    files.push(BundleFileSpec {
                        relative_target_path: rel_target.clone(),
                        payload: BundleFilePayload::FilePath {
                            source_path: vault_path,
                        },
                        component_id: Some("dll-vault".to_string()),
                        component_version: Some("override".to_string()),
                    });
                }
                log(
                    "info",
                    format!("Usando DLL A/B local para {}", rel_target.display()),
                );
            }

            log(
                "info",
                format!(
                    "Instalando {} archivos ({} componentes) con proxy {}...",
                    files.len(),
                    infos.len(),
                    proxy_dll
                ),
            );
            let req = InstallBundleRequest {
                target_dir: target_dir.clone(),
                bundle_version: core_version,
                preset_name: preset_name.clone(),
                proxy_dll: proxy_dll.trim().to_string(),
                profile_name: Some(format!("{profile_kind:?}")),
                components: infos,
                files,
            };
            install_bundle_with_progress(&req, &|m| log("info", m.to_string()))
                .map_err(|e| e.to_string())
        })();

        let _ = std::fs::remove_dir_all(&staging_root);
        match &result {
            Ok(r) => log(
                "success",
                format!(
                    "Instalación completada: {} archivos ({} respaldados).",
                    r.installed_files_count, r.backed_up_files_count
                ),
            ),
            Err(e) => log("error", e.clone()),
        }
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Debug, Clone, Serialize)]
pub struct GameUpdateEntry {
    pub game_root: PathBuf,
    pub game_name: String,
    /// "updated" | "skipped" | "failed"
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateAllGamesSummary {
    pub updated: usize,
    pub skipped: usize,
    pub failed: usize,
    pub results: Vec<GameUpdateEntry>,
}

/// Propaga las versiones más recientes actualmente en caché local a todos los juegos registrados
/// que ya tengan OptiDeck instalado, respetando su proxy DLL, componentes e `OptiScaler.ini`.
#[tauri::command]
pub async fn update_all_games(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    game_roots: Vec<PathBuf>,
) -> Result<UpdateAllGamesSummary, String> {
    let custom = state.custom_sources_path.lock().await.clone();
    let (catalog, _) = SourcesCatalog::load_merged(custom)
        .await
        .map_err(|e| e.to_string())?;
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let cache = CacheManifest::load_or_default(&paths.cache_manifest_file)
        .await
        .map_err(|e| e.to_string())?;

    tokio::task::spawn_blocking(move || -> Result<UpdateAllGamesSummary, String> {
        let log = |level: &str, msg: String| emit_log(&app, level, msg);
        let custom_opti_dll = AppPaths::load_settings()
            .custom_optiscaler_dll
            .filter(|p| p.is_file());

        let mut updated = 0usize;
        let mut skipped = 0usize;
        let mut failed = 0usize;
        let mut results: Vec<GameUpdateEntry> = Vec::with_capacity(game_roots.len());

        for raw_root in game_roots {
            let root = normalize_game_root(raw_root);
            let fallback_name = root
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| root.display().to_string());

            let mut scan = match scan_game_directory(&root) {
                Ok(s) => s,
                Err(e) => {
                    failed += 1;
                    let msg = e.to_string();
                    log("error", format!("[Update all] {fallback_name}: {msg}"));
                    results.push(GameUpdateEntry {
                        game_root: root,
                        game_name: fallback_name,
                        status: "failed".to_string(),
                        detail: msg,
                    });
                    continue;
                }
            };
            apply_exe_override_to_report(&mut scan, &paths.game_exe_overrides_file);

            let game_name = scan.primary_exe.file_name.clone();
            let target_dir = scan.target_install_dir.clone();

            let existing_manifest = match read_manifest(&target_dir) {
                Ok(Some(m)) => m,
                Ok(None) => {
                    skipped += 1;
                    results.push(GameUpdateEntry {
                        game_root: root,
                        game_name,
                        status: "skipped".to_string(),
                        detail: "not_installed".to_string(),
                    });
                    continue;
                }
                Err(e) => {
                    failed += 1;
                    let msg = e.to_string();
                    log("error", format!("[Update all] {game_name}: {msg}"));
                    results.push(GameUpdateEntry {
                        game_root: root,
                        game_name,
                        status: "failed".to_string(),
                        detail: msg,
                    });
                    continue;
                }
            };

            let proxy_dll = existing_manifest.proxy_dll.clone();
            let preset_name = existing_manifest.preset_name.clone();
            let installed_ids: HashSet<String> = existing_manifest
                .components
                .iter()
                .map(|c| c.component_id.to_ascii_lowercase())
                .collect();

            let components: Vec<ComponentSource> = catalog
                .components
                .iter()
                .filter(|c| c.enabled && installed_ids.contains(&c.id.to_ascii_lowercase()))
                .cloned()
                .collect();

            if components.is_empty() {
                skipped += 1;
                results.push(GameUpdateEntry {
                    game_root: root,
                    game_name,
                    status: "skipped".to_string(),
                    detail: "no_matching_components".to_string(),
                });
                continue;
            }

            // Preservar el OptiScaler.ini actual del juego antes de desinstalar/reinstalar
            let preserved_ini = std::fs::read_to_string(target_dir.join("OptiScaler.ini")).ok();

            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let staging_root = paths.cache_dir.join("staging").join(format!("update-{ts}"));

            let update_res = (|| -> Result<usize, String> {
                let mut files: Vec<BundleFileSpec> = Vec::new();
                let mut seen: HashSet<String> = HashSet::new();
                let mut infos: Vec<InstalledComponentInfo> = Vec::new();
                let mut core_version: Option<String> = None;
                let mut core_dll_added = false;

                for comp in &components {
                    let Some(entry) = cache.entries.get(&comp.id) else {
                        continue;
                    };
                    if !entry.local_path.exists() {
                        continue;
                    }
                    let stage = staging_root.join(sanitize_path_segment(&comp.id));
                    let extracted = stage_package(&entry.local_path, &stage)?;
                    let rels: Vec<PathBuf> = extracted
                        .iter()
                        .filter_map(|f| f.strip_prefix(&stage).ok().map(Path::to_path_buf))
                        .collect();
                    let strip = single_root(&rels);
                    let is_core = comp.category == ComponentCategory::UpscalerCore;
                    let expected: HashSet<String> = comp
                        .expected_files
                        .iter()
                        .map(|s| s.to_ascii_lowercase())
                        .collect();

                    for file in &extracted {
                        let Ok(mut rel) = file.strip_prefix(&stage).map(Path::to_path_buf) else {
                            continue;
                        };
                        if let Some(root_name) = &strip {
                            let root_lower = root_name.to_string_lossy().to_ascii_lowercase();
                            if root_lower != "optiscaler" && root_lower != "custom" {
                                if let Ok(r) = rel.strip_prefix(root_name) {
                                    rel = r.to_path_buf();
                                }
                            }
                        }
                        let targets = map_component_file_targets(
                            comp,
                            &rel,
                            &expected,
                            Some(proxy_dll.trim()),
                            false,
                        );
                        for target in targets {
                            let key = target.to_string_lossy().to_ascii_lowercase();
                            if !seen.insert(key) {
                                continue;
                            }
                            let is_proxy_target = is_core
                                && target
                                    .to_string_lossy()
                                    .eq_ignore_ascii_case(proxy_dll.trim());
                            let actual_source = if is_proxy_target {
                                core_dll_added = true;
                                custom_opti_dll.clone().unwrap_or_else(|| file.clone())
                            } else {
                                file.clone()
                            };
                            files.push(BundleFileSpec {
                                relative_target_path: target,
                                payload: BundleFilePayload::FilePath {
                                    source_path: actual_source,
                                },
                                component_id: Some(comp.id.clone()),
                                component_version: Some(entry.tag_name.clone()),
                            });
                        }
                    }

                    if is_core {
                        core_version = Some(entry.tag_name.clone());
                    }
                    infos.push(InstalledComponentInfo {
                        component_id: comp.id.clone(),
                        repo: entry.repo.clone(),
                        version_tag: entry.tag_name.clone(),
                    });
                }

                if !core_dll_added {
                    if let Some(custom_path) = &custom_opti_dll {
                        files.push(BundleFileSpec {
                            relative_target_path: PathBuf::from(proxy_dll.trim()),
                            payload: BundleFilePayload::FilePath {
                                source_path: custom_path.clone(),
                            },
                            component_id: Some("optiscaler".to_string()),
                            component_version: Some("custom".to_string()),
                        });
                        if core_version.is_none() {
                            core_version = Some("custom".to_string());
                            infos.push(InstalledComponentInfo {
                                component_id: "optiscaler".to_string(),
                                repo: "local-custom".to_string(),
                                version_tag: "custom".to_string(),
                            });
                        }
                    }
                }

                let core_version = core_version.ok_or_else(|| {
                    "OptiScaler no está en caché local; descárgalo primero.".to_string()
                })?;

                let ini_content = match preserved_ini {
                    Some(existing) if !existing.trim().is_empty() => existing,
                    _ => {
                        let has_fg = components
                            .iter()
                            .any(|c| c.category == ComponentCategory::FrameGeneration);
                        let profile_kind = if has_fg {
                            OptiProfileKind::MaxPerformanceFg
                        } else {
                            OptiProfileKind::BalancedQuality
                        };
                        generate_optiscaler_profile(&ProfileRenderRequest {
                            profile: profile_kind,
                            proxy_dll: proxy_dll.trim().to_string(),
                            override_frame_gen: None,
                            sharpness: None,
                            spoof_dxgi: None,
                            overlay_shortcut_key: None,
                        })
                        .ini_content
                    }
                };

                files.push(BundleFileSpec {
                    relative_target_path: PathBuf::from("OptiScaler.ini"),
                    payload: BundleFilePayload::InlineContent {
                        content: ini_content,
                    },
                    component_id: Some("optiscaler".to_string()),
                    component_version: Some(core_version.clone()),
                });

                // Respaldar la instalación previa (archivos, manifiesto y `_opti_backup/`) en staging
                // para poder restaurarla si `install_bundle` falla tras desinstalar.
                let snapshot_root = staging_root.join("_prev_snapshot");
                let snapshot_files_dir = snapshot_root.join("files");
                let snapshot_backup_dir = snapshot_root.join(BACKUP_DIR_NAME);
                let snapshot_manifest_path = snapshot_root.join(MANIFEST_FILENAME);
                std::fs::create_dir_all(&snapshot_files_dir).map_err(|e| e.to_string())?;

                if let Some(orig_manifest_path) =
                    find_file_in_dir_case_insensitive(&target_dir, MANIFEST_FILENAME)
                        .map_err(|e| e.to_string())?
                {
                    std::fs::copy(&orig_manifest_path, &snapshot_manifest_path)
                        .map_err(|e| e.to_string())?;
                }
                let orig_backup_dir = target_dir.join(BACKUP_DIR_NAME);
                if orig_backup_dir.is_dir() {
                    for entry in WalkDir::new(&orig_backup_dir)
                        .into_iter()
                        .filter_map(Result::ok)
                    {
                        if entry.file_type().is_file() {
                            if let Ok(rel) = entry.path().strip_prefix(&orig_backup_dir) {
                                let dst = snapshot_backup_dir.join(rel);
                                if let Some(p) = dst.parent() {
                                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                                }
                                std::fs::copy(entry.path(), &dst).map_err(|e| e.to_string())?;
                            }
                        }
                    }
                }
                for entry in &existing_manifest.files {
                    let src = target_dir.join(&entry.relative_path);
                    if src.is_file() {
                        let dst = snapshot_files_dir.join(&entry.relative_path);
                        if let Some(p) = dst.parent() {
                            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                        }
                        std::fs::copy(&src, &dst).map_err(|e| e.to_string())?;
                    }
                }

                // Desinstalar versión anterior limpiamente y reinstalar con la caché más reciente
                uninstall_bundle(&target_dir).map_err(|e| e.to_string())?;
                let req = InstallBundleRequest {
                    target_dir: target_dir.clone(),
                    bundle_version: core_version,
                    preset_name: preset_name.clone(),
                    proxy_dll: proxy_dll.trim().to_string(),
                    profile_name: existing_manifest.profile_name.clone(),
                    components: infos,
                    files,
                };
                match install_bundle(&req) {
                    Ok(installed) => Ok(installed.installed_files_count),
                    Err(install_err) => {
                        let mut rollback_errors: Vec<String> = Vec::new();
                        if snapshot_backup_dir.is_dir() {
                            for entry in WalkDir::new(&snapshot_backup_dir)
                                .into_iter()
                                .filter_map(Result::ok)
                            {
                                if entry.file_type().is_file() {
                                    if let Ok(rel) = entry.path().strip_prefix(&snapshot_backup_dir)
                                    {
                                        let dst = orig_backup_dir.join(rel);
                                        if let Some(p) = dst.parent() {
                                            if let Err(e) = std::fs::create_dir_all(p) {
                                                rollback_errors.push(e.to_string());
                                                continue;
                                            }
                                        }
                                        if let Err(e) = std::fs::copy(entry.path(), &dst) {
                                            rollback_errors.push(e.to_string());
                                        }
                                    }
                                }
                            }
                        }
                        for entry in &existing_manifest.files {
                            let src = snapshot_files_dir.join(&entry.relative_path);
                            if src.is_file() {
                                let dst = target_dir.join(&entry.relative_path);
                                if let Some(p) = dst.parent() {
                                    if let Err(e) = std::fs::create_dir_all(p) {
                                        rollback_errors.push(e.to_string());
                                        continue;
                                    }
                                }
                                if let Err(e) = std::fs::copy(&src, &dst) {
                                    rollback_errors.push(e.to_string());
                                }
                            }
                        }
                        if snapshot_manifest_path.is_file() {
                            if let Err(e) = std::fs::copy(
                                &snapshot_manifest_path,
                                target_dir.join(MANIFEST_FILENAME),
                            ) {
                                rollback_errors.push(e.to_string());
                            }
                        }
                        if rollback_errors.is_empty() {
                            Err(format!(
                                "{install_err} (rollback automático: instalación anterior restaurada)"
                            ))
                        } else {
                            Err(format!(
                                "{install_err} (rollback parcial con errores: {})",
                                rollback_errors.join("; ")
                            ))
                        }
                    }
                }
            })();

            let _ = std::fs::remove_dir_all(&staging_root);

            match update_res {
                Ok(files_count) => {
                    updated += 1;
                    log(
                        "success",
                        format!(
                            "Actualizado {} ({} archivos, proxy {}).",
                            game_name, files_count, proxy_dll
                        ),
                    );
                    results.push(GameUpdateEntry {
                        game_root: root,
                        game_name,
                        status: "updated".to_string(),
                        detail: proxy_dll,
                    });
                }
                Err(e) => {
                    failed += 1;
                    log("error", format!("Error actualizando {game_name}: {e}"));
                    results.push(GameUpdateEntry {
                        game_root: root,
                        game_name,
                        status: "failed".to_string(),
                        detail: e,
                    });
                }
            }
        }

        emit_log_i18n(
            &app,
            if failed == 0 { "success" } else { "warn" },
            "update_all_games_summary",
            serde_json::json!({
                "updated": updated,
                "skipped": skipped,
                "failed": failed
            }),
            format!(
                "Actualización masiva completada: {updated} actualizados, {skipped} omitidos, {failed} con error."
            ),
        );

        Ok(UpdateAllGamesSummary {
            updated,
            skipped,
            failed,
            results,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn uninstall_from_game(
    app: AppHandle,
    target_dir: PathBuf,
) -> Result<UninstallResult, String> {
    tokio::task::spawn_blocking(move || {
        emit_log(
            &app,
            "info",
            format!("Desinstalando de {}", target_dir.display()),
        );
        let res = uninstall_bundle_with_progress(&target_dir, &|m| emit_log(&app, "info", m))
            .map_err(|e| e.to_string());
        match &res {
            Ok(r) => emit_log(
                &app,
                "success",
                format!(
                    "Desinstalado: {} eliminados, {} originales restaurados.",
                    r.removed_files.len(),
                    r.restored_files.len()
                ),
            ),
            Err(e) => emit_log(&app, "error", e.clone()),
        }
        res
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Exporta un pack portable (`<dest_dir>/OptiScaler Portable/`) siguiendo la estructura limpia
/// de OptiScaler Frankestein con los componentes seleccionados que estén en caché.
#[tauri::command]
pub async fn export_portable_pack(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    dest_dir: PathBuf,
    selected_component_ids: Vec<String>,
    include_setup_bat: bool,
) -> Result<PortableExportResult, String> {
    let custom = state.custom_sources_path.lock().await.clone();
    let (catalog, _) = SourcesCatalog::load_merged(custom)
        .await
        .map_err(|e| e.to_string())?;
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let cache = CacheManifest::load_or_default(&paths.cache_manifest_file)
        .await
        .map_err(|e| e.to_string())?;

    let wanted: HashSet<String> = selected_component_ids
        .into_iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let components: Vec<ComponentSource> = catalog
        .components
        .iter()
        .filter(|c| c.enabled && wanted.contains(&c.id.to_ascii_lowercase()))
        .cloned()
        .collect();

    if components.is_empty() {
        return Err("Selecciona al menos un componente para exportar.".to_string());
    }

    let has_fg = components
        .iter()
        .any(|c| c.category == ComponentCategory::FrameGeneration);
    let profile_kind = if has_fg {
        OptiProfileKind::MaxPerformanceFg
    } else {
        OptiProfileKind::BalancedQuality
    };

    tokio::task::spawn_blocking(move || -> Result<PortableExportResult, String> {
        let log = |level: &str, msg: String| emit_log(&app, level, msg);
        log(
            "info",
            format!("Exportando OptiScaler Portable en {}...", dest_dir.display()),
        );

        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let staging_root = paths.cache_dir.join("staging").join(format!("portable-{ts}"));

        let result = (|| -> Result<PortableExportResult, String> {
            let mut files: Vec<BundleFileSpec> = Vec::new();
            let mut seen: HashSet<String> = HashSet::new();
            let mut has_core = false;
            let custom_opti_dll = AppPaths::load_settings()
                .custom_optiscaler_dll
                .filter(|p| p.is_file());
            let mut per_component_report: Vec<(String, String, usize, String)> = Vec::new();
            let mut skipped_report: Vec<(String, String)> = Vec::new();

            for comp in &components {
                let Some(entry) = cache.entries.get(&comp.id) else {
                    let reason = "no está descargado ni importado en caché".to_string();
                    log("warn", format!("Omitido {}: {reason}.", comp.name));
                    skipped_report.push((comp.name.clone(), reason));
                    continue;
                };
                if !entry.local_path.exists() {
                    let reason = format!(
                        "archivo en caché no encontrado en disco ({})",
                        entry.local_path.display()
                    );
                    log("warn", format!("Omitido {}: {reason}.", comp.name));
                    skipped_report.push((comp.name.clone(), reason));
                    continue;
                }

                let stage = staging_root.join(sanitize_path_segment(&comp.id));
                let extracted = stage_package(&entry.local_path, &stage)?;
                let rels: Vec<PathBuf> = extracted
                    .iter()
                    .filter_map(|f| f.strip_prefix(&stage).ok().map(Path::to_path_buf))
                    .collect();
                let strip = single_root(&rels);
                let is_core = comp.category == ComponentCategory::UpscalerCore;
                let expected: HashSet<String> = comp
                    .expected_files
                    .iter()
                    .map(|s| s.to_ascii_lowercase())
                    .collect();

                let mut comp_file_count = 0usize;
                let mut comp_buckets: HashSet<&'static str> = HashSet::new();

                for file in &extracted {
                    let Ok(mut rel) = file.strip_prefix(&stage).map(Path::to_path_buf) else {
                        continue;
                    };
                    if let Some(root_name) = &strip {
                        let root_lower = root_name.to_string_lossy().to_ascii_lowercase();
                        if root_lower != "optiscaler" && root_lower != "custom" {
                            if let Ok(r) = rel.strip_prefix(root_name) {
                                rel = r.to_path_buf();
                            }
                        }
                    }
                    let targets = map_component_file_targets(
                        comp,
                        &rel,
                        &expected,
                        None,
                        include_setup_bat,
                    );
                    for target in targets {
                        let is_root_opti = is_core
                            && target
                                .file_name()
                                .map(|n| n.to_string_lossy().eq_ignore_ascii_case("optiscaler.dll"))
                                .unwrap_or(false);
                        if is_root_opti {
                            has_core = true;
                        }

                        let key = target.to_string_lossy().to_ascii_lowercase();
                        if !seen.insert(key) {
                            continue;
                        }

                        let actual_source = if is_root_opti {
                            if let Some(custom_path) = &custom_opti_dll {
                                emit_log_i18n(
                                    &app,
                                    "info",
                                    "using_custom_opti",
                                    serde_json::json!({ "proxy": "OptiScaler.dll" }),
                                    "Usando OptiScaler.dll custom en el pack portable",
                                );
                                custom_path.clone()
                            } else {
                                file.clone()
                            }
                        } else {
                            file.clone()
                        };

                        comp_buckets.insert(classify_portable_bucket(&target));
                        comp_file_count += 1;
                        files.push(BundleFileSpec {
                            relative_target_path: target,
                            payload: BundleFilePayload::FilePath {
                                source_path: actual_source,
                            },
                            component_id: Some(comp.id.clone()),
                            component_version: Some(entry.tag_name.clone()),
                        });
                    }
                }

                if comp_file_count == 0 {
                    let reason = if !expected.is_empty() {
                        format!(
                            "el paquete '{}' no contenía ninguno de los archivos esperados ({})",
                            entry.asset_name,
                            comp.expected_files.join(", ")
                        )
                    } else {
                        format!("el paquete '{}' no produjo archivos extraíbles", entry.asset_name)
                    };
                    log("warn", format!("Omitido {}: {reason}.", comp.name));
                    skipped_report.push((comp.name.clone(), reason));
                } else {
                    let mut bucket_list: Vec<&str> = comp_buckets.into_iter().collect();
                    bucket_list.sort();
                    per_component_report.push((
                        comp.name.clone(),
                        entry.tag_name.clone(),
                        comp_file_count,
                        bucket_list.join(", "),
                    ));
                }
            }

            if !has_core {
                if let Some(custom_path) = &custom_opti_dll {
                    has_core = true;
                    files.push(BundleFileSpec {
                        relative_target_path: PathBuf::from("OptiScaler.dll"),
                        payload: BundleFilePayload::FilePath {
                            source_path: custom_path.clone(),
                        },
                        component_id: Some("optiscaler".to_string()),
                        component_version: Some("custom".to_string()),
                    });
                    per_component_report.push((
                        "OptiScaler (Custom DLL)".to_string(),
                        "custom".to_string(),
                        1,
                        "raíz".to_string(),
                    ));
                }
            }

            if !has_core {
                return Err(
                    "OptiScaler (Nightly) no está en caché o no está seleccionado. Descárgalo primero."
                        .to_string(),
                );
            }

            let generated = generate_optiscaler_profile(&ProfileRenderRequest {
                profile: profile_kind,
                proxy_dll: "dxgi.dll".to_string(),
                override_frame_gen: None,
                sharpness: None,
                spoof_dxgi: None,
                overlay_shortcut_key: None,
            });
            files.push(BundleFileSpec {
                relative_target_path: PathBuf::from("OptiScaler.ini"),
                payload: BundleFilePayload::InlineContent {
                    content: generated.ini_content,
                },
                component_id: Some("optiscaler".to_string()),
                component_version: None,
            });

            let export_res = export_portable_pack_files(&dest_dir, &files, include_setup_bat, &|m| {
                log("info", m.to_string())
            })
            .map_err(|e| e.to_string())?;

            // Conteo exacto por subcarpeta en el pack final
            let mut folder_counts: std::collections::BTreeMap<&'static str, usize> =
                std::collections::BTreeMap::new();
            for f in &files {
                *folder_counts
                    .entry(classify_portable_bucket(&f.relative_target_path))
                    .or_insert(0) += 1;
            }
            if export_res.included_setup_bat
                && !files.iter().any(|f| {
                    f.relative_target_path
                        .file_name()
                        .map(|n| n.to_string_lossy().eq_ignore_ascii_case("setup_windows.bat"))
                        .unwrap_or(false)
                })
            {
                *folder_counts.entry("raíz").or_insert(0) += 1;
            }

            log("info", "── Resumen de exportación portable ──".to_string());
            for (name, tag, count, dests) in &per_component_report {
                log(
                    "success",
                    format!("  ✓ {name} ({tag}): {count} archivos → {dests}"),
                );
            }
            for (name, reason) in &skipped_report {
                log("warn", format!("  ⚠ {name}: omitido ({reason})"));
            }
            let buckets_summary: Vec<String> = folder_counts
                .iter()
                .map(|(k, v)| format!("{k}: {v}"))
                .collect();
            log(
                "info",
                format!("  Carpetas → {}", buckets_summary.join(" | ")),
            );

            Ok(export_res)
        })();

        let _ = std::fs::remove_dir_all(&staging_root);
        match &result {
            Ok(r) => log(
                "success",
                format!(
                    "Pack portable exportado en '{}' ({} archivos, {:.1} MB).",
                    r.pack_dir.display(),
                    r.files_exported,
                    r.total_bytes as f64 / (1024.0 * 1024.0)
                ),
            ),
            Err(e) => log("error", e.clone()),
        }
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Elimina prefijos de envoltura conocidos (`OptiScaler/`, `custom/`, carpeta del mod, etc.)
/// para obtener la ruta relativa limpia del payload dentro del subdirectorio final.
fn strip_leading_segments_ci(rel: &Path, prefixes: &[&str]) -> PathBuf {
    let mut cur = rel.to_path_buf();
    loop {
        let Some(first) = cur.components().next() else {
            break;
        };
        let first_lower = first.as_os_str().to_string_lossy().to_ascii_lowercase();
        if prefixes.iter().any(|p| *p == first_lower) {
            if let Ok(rest) = cur.strip_prefix(first.as_os_str()) {
                if !rest.as_os_str().is_empty() {
                    cur = rest.to_path_buf();
                    continue;
                }
            }
        }
        break;
    }
    cur
}

/// Mapea de forma unificada cualquier archivo extraído de un componente a la estructura
/// estándar de OptiScaler v10 (`<proxy>.dll` + `OptiScaler.ini` en raíz, y todo lo demás bajo `OptiScaler/`):
/// - `OptiScaler/` (amd_fidelityfx_*, libxess*, dlssg_to_fsr3, dlss-enabler-headless, D3D12_OptiScaler/)
/// - `OptiScaler/plugins/` (`OptiPatcher.asi`, `MFGUnlocker.asi`)
/// - `OptiScaler/streamline/` (`sl.*.dll`, `NvLowLatencyVk.dll`, `nvngx_dlss*.dll`)
/// - `OptiScaler/custom/<Mod>/<Backend>/`
fn map_component_file_targets(
    comp: &ComponentSource,
    rel: &Path,
    expected: &HashSet<String>,
    proxy_dll_for_game: Option<&str>,
    include_setup_bat: bool,
) -> Vec<PathBuf> {
    let Some(name_os) = rel.file_name() else {
        return Vec::new();
    };
    let name = name_os.to_string_lossy().to_string();
    let lower = name.to_ascii_lowercase();
    let is_core = comp.category == ComponentCategory::UpscalerCore;

    // 1. Núcleo OptiScaler
    if is_core {
        if lower == "optiscaler.ini" || lower.ends_with(".sh") {
            return Vec::new();
        }
        if lower == "optiscaler.dll" {
            return vec![PathBuf::from(proxy_dll_for_game.unwrap_or("OptiScaler.dll"))];
        }
        if lower == "setup_windows.bat" {
            return if include_setup_bat {
                vec![PathBuf::from("setup_windows.bat")]
            } else {
                Vec::new()
            };
        }
        if lower.ends_with(".bat") {
            return Vec::new();
        }
        let first_seg = rel
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        return if first_seg == "optiscaler" {
            vec![rel.to_path_buf()]
        } else {
            vec![PathBuf::from("OptiScaler").join(rel)]
        };
    }

    // 2. MFG Unlocker: renombrar MFGUnlocker.dll -> OptiScaler/plugins/MFGUnlocker.asi
    if comp.id.eq_ignore_ascii_case("mfg-unlocker") {
        return if lower == "mfgunlocker.dll" || lower == "mfgunlocker.asi" {
            vec![PathBuf::from("OptiScaler")
                .join("plugins")
                .join("MFGUnlocker.asi")]
        } else {
            Vec::new()
        };
    }

    // 3. NVIDIA Streamline SDK (`OptiScaler/streamline/`): tomar solo DLLs runtime x64 (sin debug/development)
    if comp.id.eq_ignore_ascii_case("nvidia-streamline") {
        if !lower.ends_with(".dll") {
            return Vec::new();
        }
        let rel_lower = rel.to_string_lossy().to_ascii_lowercase();
        if rel_lower.contains("development")
            || rel_lower.contains("debug")
            || rel_lower.contains("arm64")
        {
            return Vec::new();
        }
        let is_streamline_dll = lower.starts_with("sl.")
            || lower == "nvlowlatencyvk.dll"
            || lower.starts_with("nvngx_");
        if !is_streamline_dll {
            return Vec::new();
        }
        return vec![PathBuf::from("OptiScaler").join("streamline").join(&name)];
    }

    // 4. NVIDIA DLSS Runtime DLLs -> `OptiScaler/streamline/` (plano, sin subcarpetas del SDK)
    if comp.id.eq_ignore_ascii_case("dlss-runtime-dlls") {
        if !expected.is_empty() && !expected.contains(&lower) {
            return Vec::new();
        }
        return vec![PathBuf::from("OptiScaler").join("streamline").join(&name)];
    }

    // 4b. DittoSR (`Vancete/DittoSR`): `OptiScaler/custom/DittoSR/FFX/`
    //     (amd_fidelityfx_dx12.dll, amd_fidelityfx_loader_dx12.dll, amd_fidelityfx_vk.dll, libxess.dll, nvngx.dll)
    if comp.id.eq_ignore_ascii_case("dittosr") {
        let segs: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
            .collect();
        let in_build = segs.first().map(|s| s.as_str()) == Some("build");
        let in_ffx = segs.iter().any(|s| s == "ffx");
        if (in_build || in_ffx || segs.len() == 1) && lower.ends_with(".dll") {
            return vec![PathBuf::from("OptiScaler")
                .join("custom")
                .join("DittoSR")
                .join("FFX")
                .join(&name)];
        }
        return Vec::new();
    }

    // 4c. HelixSR Suite (`lonewolf0622/HelixSR`): estructura estándar OptiScaler v10:
    //     - FSR 4.1.1 HLX (DX12):     `OptiScaler/custom/FSR 4.1.1 HLX/FFX/`
    //     - FSR 4.1.1VK HLX (Vulkan): `OptiScaler/custom/FSR 4.1.1VK HLX/ffx_vk/`
    //     - DLSS 3.7 HLX:             `OptiScaler/custom/DLSS 3.7 HLX/DLSS/` (helixsr.dll, helixsr.ini)
    //     - HelixSR-FG:               `OptiScaler/custom/HelixSR-FG/dlssg/` (nvngx_dlssg.dll, helixsr.ini)
    if comp.id.eq_ignore_ascii_case("helixsr-hlx") {
        let segs: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
            .collect();

        // a) Subcarpetas estructuradas bajo `helixsr-scaler/OptiScaler/custom/<Mod>/<Backend>/...`
        //    o `OptiScaler/custom/<Mod>/<Backend>/...`
        let custom_idx = segs.iter().position(|s| s == "custom");
        if let Some(cidx) = custom_idx {
            if segs.len() > cidx + 2 {
                let mod_name = segs[cidx + 1].as_str();
                let backend = segs[cidx + 2].as_str();
                let tail: PathBuf = rel.components().skip(cidx + 3).collect();
                if !tail.as_os_str().is_empty() {
                    if mod_name == "hlx fsr 4 full" || mod_name == "fsr 4.1.1 hlx" {
                        return vec![PathBuf::from("OptiScaler")
                            .join("custom")
                            .join("FSR 4.1.1 HLX")
                            .join("FFX")
                            .join(&tail)];
                    }
                    if mod_name == "hlx fsr 4" || mod_name == "fsr 4.1.1vk hlx" {
                        let sub = if backend == "ffx" { "FFX" } else { "ffx_vk" };
                        let folder = if sub == "FFX" {
                            "FSR 4.1.1 HLX"
                        } else {
                            "FSR 4.1.1VK HLX"
                        };
                        return vec![PathBuf::from("OptiScaler")
                            .join("custom")
                            .join(folder)
                            .join(sub)
                            .join(&tail)];
                    }
                    if mod_name == "dlss 3.7 hlx" {
                        return vec![PathBuf::from("OptiScaler")
                            .join("custom")
                            .join("DLSS 3.7 HLX")
                            .join("DLSS")
                            .join(&tail)];
                    }
                    if mod_name == "helixsr-fg" {
                        return vec![PathBuf::from("OptiScaler")
                            .join("custom")
                            .join("HelixSR-FG")
                            .join("dlssg")
                            .join(&tail)];
                    }
                    // Cualquier otro mod custom dentro de HelixSR se conserva tal cual bajo `OptiScaler/custom/`
                    let rest: PathBuf = rel.components().skip(cidx + 1).collect();
                    return vec![PathBuf::from("OptiScaler").join("custom").join(rest)];
                }
            }
        }

        // b) `helixsr.dll` / `helixsr.ini` en la raíz del paquete -> `OptiScaler/custom/DLSS 3.7 HLX/DLSS/`
        if segs.len() == 1 && (lower == "helixsr.dll" || lower == "helixsr.ini") {
            return vec![PathBuf::from("OptiScaler")
                .join("custom")
                .join("DLSS 3.7 HLX")
                .join("DLSS")
                .join(&name)];
        }

        // c) Subcarpeta local importada directamente (`DLSS/...`, `FFX/...`, `ffx_vk/...`, `dlssg/...`)
        if segs.len() >= 2 {
            let tail: PathBuf = rel.components().skip(1).collect();
            match segs[0].as_str() {
                "dlss" => {
                    return vec![PathBuf::from("OptiScaler")
                        .join("custom")
                        .join("DLSS 3.7 HLX")
                        .join("DLSS")
                        .join(tail)];
                }
                "ffx" => {
                    return vec![PathBuf::from("OptiScaler")
                        .join("custom")
                        .join("FSR 4.1.1 HLX")
                        .join("FFX")
                        .join(tail)];
                }
                "ffx_vk" => {
                    return vec![PathBuf::from("OptiScaler")
                        .join("custom")
                        .join("FSR 4.1.1VK HLX")
                        .join("ffx_vk")
                        .join(tail)];
                }
                "dlssg" => {
                    return vec![PathBuf::from("OptiScaler")
                        .join("custom")
                        .join("HelixSR-FG")
                        .join("dlssg")
                        .join(tail)];
                }
                _ => {}
            }
        }

        return Vec::new();
    }

    // 4d. NoExcuse-FG: copiar tanto a `OptiScaler/custom/NoExcuse-FG/dlssg/`
    //     como a `OptiScaler/custom/NoExcuse-FG/ffx_fg/`
    if comp.id.eq_ignore_ascii_case("noexcuse-fg") {
        let payload_rel = strip_leading_segments_ci(
            rel,
            &["optiscaler", "custom", "noexcuse-fg", "dlssg", "ffx_fg"],
        );
        if payload_rel.as_os_str().is_empty() {
            return Vec::new();
        }
        return vec![
            PathBuf::from("OptiScaler")
                .join("custom")
                .join("NoExcuse-FG")
                .join("dlssg")
                .join(&payload_rel),
            PathBuf::from("OptiScaler")
                .join("custom")
                .join("NoExcuse-FG")
                .join("ffx_fg")
                .join(&payload_rel),
        ];
    }

    // 4e. XeFG (`dlssg_to_xefg`): `OptiScaler/custom/XeFG/dlssg/dlssg_to_xefg_intel_is_better.dll`
    if comp.id.eq_ignore_ascii_case("dlssg_to_xefg") {
        if lower == "dlssg_to_xefg_intel_is_better.dll"
            || lower.ends_with(".dll")
            || lower.ends_with(".ini")
        {
            return vec![PathBuf::from("OptiScaler")
                .join("custom")
                .join("XeFG")
                .join("dlssg")
                .join(&name)];
        }
        return Vec::new();
    }

    // 4f. Apex Neural Rendering FG (`anr-fg`): `OptiScaler/custom/Apex Neural Rendering FG/dlssg/`
    if comp.id.eq_ignore_ascii_case("anr-fg") {
        let payload_rel = strip_leading_segments_ci(
            rel,
            &[
                "optiscaler",
                "custom",
                "apex neural rendering fg",
                "anr",
                "dlssg",
            ],
        );
        if payload_rel.as_os_str().is_empty() {
            return Vec::new();
        }
        return vec![PathBuf::from("OptiScaler")
            .join("custom")
            .join("Apex Neural Rendering FG")
            .join("dlssg")
            .join(payload_rel)];
    }

    // 5. Componentes con `install_subdir` (ej. `OptiScaler/custom/<Mod>` o `OptiScaler`)
    if let Some(subdir) = &comp.install_subdir {
        let first_seg = rel
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let subdir_path = PathBuf::from(subdir);
        let last_subdir_seg = subdir_path
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();

        return if first_seg == "optiscaler" {
            vec![rel.to_path_buf()]
        } else if first_seg == "custom" && subdir.eq_ignore_ascii_case("OptiScaler") {
            vec![PathBuf::from("OptiScaler").join(rel)]
        } else if !last_subdir_seg.is_empty() && first_seg == last_subdir_seg {
            if let Ok(stripped) = rel.strip_prefix(
                rel.components()
                    .next()
                    .map(|c| c.as_os_str())
                    .unwrap_or_default(),
            ) {
                vec![subdir_path.join(stripped)]
            } else {
                vec![subdir_path.join(rel)]
            }
        } else {
            vec![subdir_path.join(rel)]
        };
    }

    // 6. Resto de componentes (XeSS, Nukem dlssg-to-fsr3, OptiPatcher, DLSS Enabler):
    //    `.asi` -> `OptiScaler/plugins/`, DLLs runtime -> `OptiScaler/`
    if !expected.is_empty() && !expected.contains(&lower) {
        return Vec::new();
    }
    if lower.ends_with(".asi") {
        vec![PathBuf::from("OptiScaler").join("plugins").join(&name)]
    } else {
        vec![PathBuf::from("OptiScaler").join(&name)]
    }
}

/// Clasifica una ruta relativa del pack portable para el resumen en el Registro.
fn classify_portable_bucket(rel: &Path) -> &'static str {
    let mut comps = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase());
    let first = comps.next().unwrap_or_default();
    let second = comps.next().unwrap_or_default();
    if first != "optiscaler" {
        return "raíz";
    }
    match second.as_str() {
        "custom" => "OptiScaler/custom/",
        "plugins" => "OptiScaler/plugins/",
        "streamline" => "OptiScaler/streamline/",
        "d3d12_optiscaler" => "OptiScaler/D3D12_OptiScaler/",
        _ => "OptiScaler/",
    }
}

/// Abre una carpeta en el explorador nativo del sistema operativo.
#[tauri::command]
pub fn open_folder_in_explorer(path: PathBuf) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("La carpeta '{}' no existe.", path.display()));
    }
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("explorer");
        c.arg(&path);
        c
    };
    #[cfg(target_os = "linux")]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&path);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(&path);
        c
    };

    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Abre una URL externa (`https://` o `http://`) en el navegador predeterminado del sistema operativo.
#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err("Solo se permiten URLs http:// o https://.".to_string());
    }
    if trimmed.chars().any(|c| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '"' | '\'' | '&' | '|' | ';' | '<' | '>' | '`' | '$' | '^')
    }) {
        return Err("La URL contiene caracteres no permitidos.".to_string());
    }

    #[cfg(target_os = "windows")]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let mut c = std::process::Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", trimmed]);
        c.creation_flags(CREATE_NO_WINDOW);
        c
    };
    #[cfg(target_os = "linux")]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(trimmed);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(trimmed);
        c
    };

    cmd.spawn()
        .map_err(|e| format!("No se pudo abrir el enlace en el navegador: {e}"))?;
    Ok(())
}

/// Lanza directamente el ejecutable `.exe` del juego usando su carpeta como directorio de trabajo.
/// En Linux está deshabilitado porque los juegos deben lanzarse desde Steam, Heroic o Lutris con Proton/Wine.
#[tauri::command]
pub fn launch_game_exe(app: AppHandle, exe_path: PathBuf) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let _ = (app, exe_path);
        return Err(
            "En Linux debes lanzar el juego desde tu launcher (Steam, Heroic o Lutris) usando las variables de entorno mostradas."
                .to_string(),
        );
    }

    #[cfg(not(target_os = "linux"))]
    {
        if !exe_path.exists() || !exe_path.is_file() {
            return Err(format!(
                "No se encontró el ejecutable '{}'.",
                exe_path.display()
            ));
        }
        let work_dir = exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));

        #[cfg(target_os = "windows")]
        let mut cmd = {
            let mut c = std::process::Command::new(&exe_path);
            c.current_dir(&work_dir);
            c
        };

        #[cfg(not(target_os = "windows"))]
        let mut cmd = {
            let mut c = std::process::Command::new("open");
            c.arg(&work_dir);
            c
        };

        cmd.spawn()
            .map_err(|e| format!("No se pudo lanzar el juego: {e}"))?;
        emit_log(&app, "info", format!("Lanzando {}", exe_path.display()));
        Ok(())
    }
}

/// Ajustes rápidos editables de `OptiScaler.ini`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickIniConfig {
    pub overlay_menu: bool,
    #[serde(default = "default_true_bool")]
    pub show_fps: bool,
    #[serde(default = "default_true_bool")]
    pub dxgi_spoof: bool,
    #[serde(default)]
    pub override_sharpness: bool,
    #[serde(default)]
    pub sharpness: f32,
    pub hdr_enabled: bool,
    pub shortcut_key: String,
    pub fps_cap: u32,
    #[serde(default = "default_auto_str")]
    pub dx12_upscaler: String,
    #[serde(default = "default_auto_str")]
    pub fg_type: String,
    #[serde(default = "default_true_bool")]
    pub streamline_spoofing: bool,
    #[serde(default = "default_true_bool")]
    pub load_asi_plugins: bool,
}

impl Default for QuickIniConfig {
    fn default() -> Self {
        Self {
            overlay_menu: true,
            show_fps: true,
            dxgi_spoof: true,
            override_sharpness: false,
            sharpness: 0.30,
            hdr_enabled: false,
            shortcut_key: "0x2D".to_string(),
            fps_cap: 0,
            dx12_upscaler: "auto".to_string(),
            fg_type: "auto".to_string(),
            streamline_spoofing: true,
            load_asi_plugins: true,
        }
    }
}

fn default_true_bool() -> bool {
    true
}

fn default_auto_str() -> String {
    "auto".to_string()
}

pub fn load_global_ini_config_from(file: &Path) -> Option<QuickIniConfig> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|raw| serde_json::from_str::<QuickIniConfig>(&raw).ok())
}

pub fn save_global_ini_config_to(file: &Path, config: &QuickIniConfig) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    std::fs::write(file, json.as_bytes()).map_err(|e| e.to_string())
}

/// Parsea de forma segura los parámetros clave de `OptiScaler.ini` respetando sus secciones.
pub fn parse_quick_ini(content: &str) -> QuickIniConfig {
    let mut cfg = QuickIniConfig::default();

    let mut current_section = String::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            current_section = line[1..line.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            let as_bool = val.eq_ignore_ascii_case("true") || val == "1";
            match (current_section.as_str(), key.as_str()) {
                ("menu", "overlaymenu") | ("", "overlaymenu") => cfg.overlay_menu = as_bool,
                ("menu", "showfps") | ("", "showfps") => cfg.show_fps = as_bool,
                ("menu", "shortcutkey") | ("", "shortcutkey") => {
                    if !val.is_empty() {
                        cfg.shortcut_key = val.to_string();
                    }
                }
                ("spoofing", "dxgi") => cfg.dxgi_spoof = as_bool,
                ("spoofing", "streamlinespoofing") => cfg.streamline_spoofing = as_bool,
                ("upscalers", "dx12upscaler") => {
                    if !val.is_empty() {
                        let lower = val.to_ascii_lowercase();
                        cfg.dx12_upscaler = match lower.as_str() {
                            "auto" | "dlss" | "xess" | "fsr31" | "fsr22" => lower,
                            _ => val.to_string(),
                        };
                    }
                }
                ("framegen", "fgtype") => {
                    if !val.is_empty() {
                        let lower = val.to_ascii_lowercase();
                        cfg.fg_type = match lower.as_str() {
                            "auto" | "nofg" | "nukems" | "optifg" => lower,
                            _ => val.to_string(),
                        };
                    }
                }
                ("plugins", "loadasiplugins") => cfg.load_asi_plugins = as_bool,
                ("sharpness", "overridesharpness") | ("", "overridesharpness") => {
                    cfg.override_sharpness = as_bool;
                }
                ("sharpness", "sharpness") | ("", "sharpness") => {
                    if let Ok(n) = val.parse::<f32>() {
                        cfg.sharpness = n.clamp(0.0, 1.0);
                    }
                }
                (_, "enablehdr") | (_, "forcehdr") => cfg.hdr_enabled = as_bool,
                (_, "framelimit") | (_, "fpscap") => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.fps_cap = n;
                    }
                }
                _ => {}
            }
        }
    }

    cfg
}

/// Modifica únicamente las claves configurables dentro de `OptiScaler.ini` preservando el resto del archivo intacto.
pub fn apply_quick_ini(content: &str, config: &QuickIniConfig) -> String {
    let clamped_sharpness = config.sharpness.clamp(0.0, 1.0);
    let mut updated = set_ini_key(
        content,
        "Menu",
        "OverlayMenu",
        if config.overlay_menu { "true" } else { "false" },
    );
    updated = set_ini_key(
        &updated,
        "Menu",
        "ShowFps",
        if config.show_fps { "true" } else { "false" },
    );
    updated = set_ini_key(&updated, "Menu", "ShortcutKey", config.shortcut_key.trim());
    updated = set_ini_key(
        &updated,
        "Spoofing",
        "Dxgi",
        if config.dxgi_spoof { "true" } else { "false" },
    );
    updated = set_ini_key(
        &updated,
        "Spoofing",
        "StreamlineSpoofing",
        if config.streamline_spoofing {
            "true"
        } else {
            "false"
        },
    );
    let dx12 = config.dx12_upscaler.trim();
    if !dx12.is_empty() {
        updated = set_ini_key(&updated, "Upscalers", "Dx12Upscaler", dx12);
    }
    let fg = config.fg_type.trim();
    if !fg.is_empty() {
        updated = set_ini_key(&updated, "FrameGen", "FGType", fg);
    }
    updated = set_ini_key(
        &updated,
        "Plugins",
        "LoadAsiPlugins",
        if config.load_asi_plugins {
            "true"
        } else {
            "false"
        },
    );
    updated = set_ini_key(
        &updated,
        "Sharpness",
        "OverrideSharpness",
        if config.override_sharpness { "true" } else { "false" },
    );
    updated = set_ini_key(
        &updated,
        "Sharpness",
        "Sharpness",
        &format!("{clamped_sharpness:.2}"),
    );
    updated = set_ini_key(
        &updated,
        "HDR",
        "EnableHDR",
        if config.hdr_enabled { "true" } else { "false" },
    );
    updated = set_ini_key(
        &updated,
        "Framerate",
        "FrameLimit",
        &config.fps_cap.to_string(),
    );
    updated
}

/// Devuelve el perfil global/default de `OptiScaler.ini` (o valores por defecto si no se ha guardado aún).
#[tauri::command]
pub fn get_global_ini_config() -> Result<QuickIniConfig, String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    Ok(load_global_ini_config_from(&paths.global_ini_profile_file).unwrap_or_default())
}

/// Guarda el perfil global/default de `OptiScaler.ini` que se aplicará automáticamente a nuevas instalaciones.
#[tauri::command]
pub fn save_global_ini_config(app: AppHandle, config: QuickIniConfig) -> Result<(), String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    save_global_ini_config_to(&paths.global_ini_profile_file, &config)?;
    emit_log(
        &app,
        "success",
        format!(
            "Perfil global de OptiScaler.ini guardado (DX12={}, FG={}, DxgiSpoof={}, StreamlineSpoof={}, ASI={}).",
            config.dx12_upscaler,
            config.fg_type,
            config.dxgi_spoof,
            config.streamline_spoofing,
            config.load_asi_plugins
        ),
    );
    Ok(())
}

/// Lee los valores clave de `<target_dir>/OptiScaler.ini`.
#[tauri::command]
pub fn read_optiscaler_ini(target_dir: PathBuf) -> Result<QuickIniConfig, String> {
    let ini_path = target_dir.join("OptiScaler.ini");
    if !ini_path.is_file() {
        return Err("No existe OptiScaler.ini en la carpeta del juego.".to_string());
    }
    let content = std::fs::read_to_string(&ini_path).map_err(|e| e.to_string())?;
    Ok(parse_quick_ini(&content))
}

/// Actualiza en sitio los ajustes rápidos dentro de `<target_dir>/OptiScaler.ini` preservando el resto del archivo.
#[tauri::command]
pub fn write_optiscaler_ini(
    app: AppHandle,
    target_dir: PathBuf,
    config: QuickIniConfig,
) -> Result<(), String> {
    let ini_path = target_dir.join("OptiScaler.ini");
    let content = if ini_path.is_file() {
        std::fs::read_to_string(&ini_path).map_err(|e| e.to_string())?
    } else if target_dir.is_dir() {
        generate_optiscaler_profile(&ProfileRenderRequest {
            profile: OptiProfileKind::BalancedQuality,
            proxy_dll: "dxgi.dll".to_string(),
            override_frame_gen: None,
            sharpness: None,
            spoof_dxgi: None,
            overlay_shortcut_key: None,
        })
        .ini_content
    } else {
        return Err("No existe la carpeta destino del juego.".to_string());
    };
    let updated = apply_quick_ini(&content, &config);

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp_ini = target_dir.join(format!(
        ".OptiScaler.ini.{}.{nanos}.tmp",
        std::process::id()
    ));
    let write_res = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp_ini)?;
        f.write_all(updated.as_bytes())?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp_ini);
        return Err(e.to_string());
    }
    if let Err(e) = std::fs::rename(&tmp_ini, &ini_path) {
        let _ = std::fs::remove_file(&tmp_ini);
        return Err(e.to_string());
    }
    emit_log(
        &app,
        "success",
        format!(
            "OptiScaler.ini guardado (DX12={}, FG={}, Overlay={}, ShowFps={}, DxgiSpoof={}, Sharpness={:.2}, HDR={}, FPS Cap={}).",
            config.dx12_upscaler,
            config.fg_type,
            config.overlay_menu,
            config.show_fps,
            config.dxgi_spoof,
            config.sharpness.clamp(0.0, 1.0),
            config.hdr_enabled,
            config.fps_cap
        ),
    );
    Ok(())
}

fn sha256_bytes_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Cambia en caliente (hot-swap) el `PROXY DLL` de un juego ya instalado sin desinstalar ni reinstalar,
/// respetando y preservando cualquier backup limpio del juego en `_opti_backup/`.
pub fn hot_swap_proxy_dll_in(
    target_dir: &Path,
    new_proxy_dll: &str,
) -> Result<InstalledSummary, String> {
    let new_proxy = new_proxy_dll.trim();
    if !PROXY_DLL_CANDIDATES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(new_proxy))
    {
        return Err(format!("Proxy DLL no soportado: '{new_proxy}'"));
    }

    let manifest_path = find_file_in_dir_case_insensitive(target_dir, MANIFEST_FILENAME)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| {
            "No hay una instalación gestionada de OptiDeck en este juego.".to_string()
        })?;
    let raw = std::fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?;
    let mut manifest: crate::core::installer::InstallManifest =
        serde_json::from_str(&raw).map_err(|e| e.to_string())?;

    let old_proxy = manifest.proxy_dll.clone();
    if old_proxy.eq_ignore_ascii_case(new_proxy) {
        return Ok(InstalledSummary {
            optiscaler_version: manifest
                .components
                .iter()
                .find(|c| c.component_id == "optiscaler")
                .map(|c| c.version_tag.clone())
                .or_else(|| Some(manifest.bundle_version.clone())),
            component_ids: manifest
                .components
                .iter()
                .map(|c| c.component_id.clone())
                .collect(),
            bundle_version: manifest.bundle_version,
            preset_name: manifest.preset_name,
            proxy_dll: manifest.proxy_dll,
            files_count: manifest.files.len(),
        });
    }

    let old_proxy_path = find_file_in_dir_case_insensitive(target_dir, &old_proxy)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("No se encontró el proxy DLL actual '{old_proxy}' en el juego."))?;
    let proxy_bytes = std::fs::read(&old_proxy_path).map_err(|e| e.to_string())?;
    let proxy_size = proxy_bytes.len() as u64;
    let proxy_sha = sha256_bytes_hex(&proxy_bytes);

    let backup_dir = target_dir.join(BACKUP_DIR_NAME);

    // 1. Verificar que el backup exista (si el proxy reemplazó un archivo original del juego)
    //    y restaurar primero antes de borrar el proxy viejo; si falta el backup, abortar con error.
    let old_backup_plan: Option<(PathBuf, PathBuf)> = manifest
        .files
        .iter()
        .find(|f| {
            f.relative_path
                .to_string_lossy()
                .eq_ignore_ascii_case(&old_proxy)
        })
        .filter(|entry| entry.replaced_original)
        .map(|old_entry| -> Result<(PathBuf, PathBuf), String> {
            let backup_rel = old_entry.backup_relative_path.as_ref().ok_or_else(|| {
                format!(
                    "Falta la ruta de backup del proxy original '{old_proxy}'; operación abortada."
                )
            })?;
            let backup_src = backup_dir.join(backup_rel);
            if !backup_src.is_file() {
                return Err(format!(
                    "No se encontró el backup original '{}' en '_opti_backup/'; operación abortada.",
                    backup_rel.display()
                ));
            }
            let restore_rel = old_entry
                .original_relative_path
                .as_ref()
                .unwrap_or(backup_rel);
            let restore_dst = target_dir.join(restore_rel);
            Ok((backup_src, restore_dst))
        })
        .transpose()?;

    if let Some((backup_src, restore_dst)) = old_backup_plan {
        if let Some(p) = restore_dst.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let same_path = std::fs::canonicalize(&restore_dst)
            .ok()
            .zip(std::fs::canonicalize(&old_proxy_path).ok())
            .map(|(a, b)| a == b)
            .unwrap_or(false);
        std::fs::copy(&backup_src, &restore_dst)
            .map_err(|e| format!("No se pudo restaurar el archivo original desde backup: {e}"))?;
        if !same_path && old_proxy_path.exists() {
            std::fs::remove_file(&old_proxy_path).map_err(|e| e.to_string())?;
        }
        let _ = std::fs::remove_file(&backup_src);
    } else {
        std::fs::remove_file(&old_proxy_path).map_err(|e| e.to_string())?;
    }

    // 2. Si el nuevo proxy ya existe en la carpeta del juego (archivo original), respaldarlo sin sobrescribir backups limpios previos
    let mut new_replaced_original = false;
    let mut new_original_rel: Option<PathBuf> = None;
    let mut new_backup_rel: Option<PathBuf> = None;

    if let Some(existing_target) =
        find_file_in_dir_case_insensitive(target_dir, new_proxy).map_err(|e| e.to_string())?
    {
        if existing_target.is_file() {
            let orig_rel = existing_target
                .strip_prefix(target_dir)
                .unwrap_or_else(|_| Path::new(new_proxy))
                .to_path_buf();
            let backup_dest = backup_dir.join(&orig_rel);
            if !backup_dest.exists() {
                if let Some(bp) = backup_dest.parent() {
                    std::fs::create_dir_all(bp).map_err(|e| e.to_string())?;
                }
                std::fs::copy(&existing_target, &backup_dest).map_err(|e| e.to_string())?;
            }
            std::fs::remove_file(&existing_target).map_err(|e| e.to_string())?;
            new_replaced_original = true;
            new_original_rel = Some(orig_rel.clone());
            new_backup_rel = Some(orig_rel);
        }
    }

    // 3. Escribir el nuevo proxy DLL en la carpeta del juego
    let new_proxy_path = target_dir.join(new_proxy);
    std::fs::write(&new_proxy_path, &proxy_bytes).map_err(|e| e.to_string())?;

    // 4. Actualizar manifiesto atómicamente
    if let Some(entry) = manifest.files.iter_mut().find(|f| {
        f.relative_path
            .to_string_lossy()
            .eq_ignore_ascii_case(&old_proxy)
    }) {
        entry.relative_path = PathBuf::from(new_proxy);
        entry.sha256 = proxy_sha;
        entry.size_bytes = proxy_size;
        entry.replaced_original = new_replaced_original;
        entry.original_relative_path = new_original_rel;
        entry.backup_relative_path = new_backup_rel;
    } else {
        manifest
            .files
            .push(crate::core::installer::ManifestFileEntry {
                relative_path: PathBuf::from(new_proxy),
                sha256: proxy_sha,
                size_bytes: proxy_size,
                replaced_original: new_replaced_original,
                original_relative_path: new_original_rel,
                backup_relative_path: new_backup_rel,
                component_id: Some("optiscaler".to_string()),
                component_version: None,
            });
    }
    manifest.proxy_dll = new_proxy.to_string();

    let serialized = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    let tmp = manifest_path.with_extension("json.tmp");
    std::fs::write(&tmp, serialized.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &manifest_path).map_err(|e| e.to_string())?;

    Ok(InstalledSummary {
        optiscaler_version: manifest
            .components
            .iter()
            .find(|c| c.component_id == "optiscaler")
            .map(|c| c.version_tag.clone())
            .or_else(|| Some(manifest.bundle_version.clone())),
        component_ids: manifest
            .components
            .iter()
            .map(|c| c.component_id.clone())
            .collect(),
        bundle_version: manifest.bundle_version,
        preset_name: manifest.preset_name,
        proxy_dll: manifest.proxy_dll,
        files_count: manifest.files.len(),
    })
}

#[tauri::command]
pub fn hot_swap_proxy_dll(
    app: AppHandle,
    target_dir: PathBuf,
    new_proxy_dll: String,
) -> Result<InstalledSummary, String> {
    let summary = hot_swap_proxy_dll_in(&target_dir, &new_proxy_dll)?;
    emit_log(
        &app,
        "success",
        format!(
            "Hot-swap de Proxy DLL completado: ahora usando {}",
            summary.proxy_dll
        ),
    );
    Ok(summary)
}

/// Reemplaza en caliente (hot-swap) una DLL individual (`proxy`, `fsr`, `dlss`, `xess`) en un juego ya instalado
/// sin desinstalar el stack ni sobrescribir backups originales existentes en `_opti_backup/`.
pub fn hot_swap_game_dll_in(
    target_dir: &Path,
    kind: &str,
    source_dll_path: &Path,
) -> Result<String, String> {
    if !source_dll_path.is_file() {
        return Err(format!(
            "No se encontró el archivo DLL seleccionado: '{}'.",
            source_dll_path.display()
        ));
    }
    let ext = source_dll_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "dll" {
        return Err("Selecciona un archivo .dll válido.".to_string());
    }

    let norm_kind = kind.trim().to_ascii_lowercase();
    let backup_dir = target_dir.join(BACKUP_DIR_NAME);

    if norm_kind == "proxy" {
        let manifest_path = find_file_in_dir_case_insensitive(target_dir, MANIFEST_FILENAME)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| {
                "No hay una instalación gestionada de OptiDeck en este juego.".to_string()
            })?;
        let raw = std::fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?;
        let mut manifest: crate::core::installer::InstallManifest =
            serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        let proxy_name = manifest.proxy_dll.clone();
        let dest_path = target_dir.join(&proxy_name);

        // Respaldar el proxy instalado previamente solo en `_opti_backup/hotswap/` (nunca pisar backup limpio del juego)
        let hotswap_backup = backup_dir.join("hotswap").join(&proxy_name);
        if dest_path.is_file() && !hotswap_backup.exists() {
            if let Some(bp) = hotswap_backup.parent() {
                std::fs::create_dir_all(bp).map_err(|e| e.to_string())?;
            }
            std::fs::copy(&dest_path, &hotswap_backup).map_err(|e| {
                format!("No se pudo respaldar {proxy_name} antes del hot-swap: {e}")
            })?;
        }

        let bytes = std::fs::read(source_dll_path).map_err(|e| e.to_string())?;
        std::fs::write(&dest_path, &bytes).map_err(|e| e.to_string())?;

        if let Some(entry) = manifest.files.iter_mut().find(|f| {
            f.relative_path
                .to_string_lossy()
                .eq_ignore_ascii_case(&proxy_name)
        }) {
            entry.sha256 = sha256_bytes_hex(&bytes);
            entry.size_bytes = bytes.len() as u64;
        }
        let serialized = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
        let tmp = manifest_path.with_extension("json.tmp");
        std::fs::write(&tmp, serialized.as_bytes()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &manifest_path).map_err(|e| e.to_string())?;

        return Ok(proxy_name);
    }

    let Some((canonical_name, rel_target)) =
        crate::commands::extras_cmds::upscaler_dll_spec(&norm_kind)
    else {
        return Err(format!("Tipo de DLL no soportado para hot-swap: '{kind}'"));
    };

    let dest_path = target_dir.join(&rel_target);
    let backup_path = backup_dir.join("dll_ab").join(&rel_target);

    // Preservar backup limpio existente: solo respaldar si no existe ya
    if dest_path.is_file() && !backup_path.exists() {
        if let Some(bp) = backup_path.parent() {
            std::fs::create_dir_all(bp).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&dest_path, &backup_path).map_err(|e| {
            format!("No se pudo respaldar {canonical_name} antes del hot-swap: {e}")
        })?;
    }
    if let Some(dp) = dest_path.parent() {
        std::fs::create_dir_all(dp).map_err(|e| e.to_string())?;
    }
    std::fs::copy(source_dll_path, &dest_path)
        .map_err(|e| format!("No se pudo copiar {canonical_name}: {e}"))?;

    Ok(canonical_name.to_string())
}

#[tauri::command]
pub fn hot_swap_game_dll(
    app: AppHandle,
    target_dir: PathBuf,
    kind: String,
    source_dll_path: PathBuf,
) -> Result<String, String> {
    let swapped = hot_swap_game_dll_in(&target_dir, &kind, &source_dll_path)?;
    emit_log(
        &app,
        "success",
        format!("Hot-swap de DLL completado: {swapped} reemplazado sin reinstalar."),
    );
    Ok(swapped)
}

fn set_ini_key(content: &str, section: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    let target_section = format!("[{}]", section.to_ascii_lowercase());
    let target_key = key.to_ascii_lowercase();

    let mut in_section = false;
    let mut section_end_idx: Option<usize> = None;

    for (idx, line) in lines.iter_mut().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_section {
                section_end_idx = Some(idx);
                break;
            }
            if trimmed.to_ascii_lowercase() == target_section {
                in_section = true;
            }
            continue;
        }
        if in_section {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim().to_ascii_lowercase() == target_key {
                    *line = format!("{key}={value}");
                    return lines.join("\n") + "\n";
                }
            }
        }
    }

    if in_section {
        let insert_at = section_end_idx.unwrap_or(lines.len());
        lines.insert(insert_at, format!("{key}={value}"));
    } else {
        if !lines.last().map(|l| l.is_empty()).unwrap_or(true) {
            lines.push(String::new());
        }
        lines.push(format!("[{section}]"));
        lines.push(format!("{key}={value}"));
    }
    lines.join("\n") + "\n"
}

fn detect_image_mime_from_magic(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Lee una imagen local (carátula personalizada) y devuelve un Data URL base64 seguro para el WebView.
#[tauri::command]
pub fn read_image_data_url(path: PathBuf) -> Result<String, String> {
    const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err("La imagen supera el límite de 8 MB.".to_string());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err("La imagen supera el límite de 8 MB.".to_string());
    }
    let mime = detect_image_mime_from_magic(&bytes).ok_or_else(|| {
        "Formato de imagen no válido o no soportado (solo PNG, JPEG, WebP o GIF).".to_string()
    })?;
    Ok(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

/// Extrae el icono incrustado de un `.exe` en Windows como Data URL PNG (devuelve `None` en Linux).
#[tauri::command]
pub async fn extract_exe_icon_data_url(exe_path: PathBuf) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        tokio::task::spawn_blocking(move || {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            if !exe_path.is_file() {
                return None;
            }
            let escaped = exe_path.to_string_lossy().replace('\'', "''");
            let ps = format!(
                "Add-Type -AssemblyName System.Drawing; \
                 $ico = [System.Drawing.Icon]::ExtractAssociatedIcon('{escaped}'); \
                 if ($ico) {{ \
                   $ms = New-Object System.IO.MemoryStream; \
                   $ico.ToBitmap().Save($ms, [System.Drawing.Imaging.ImageFormat]::Png); \
                   [Convert]::ToBase64String($ms.ToArray()) \
                 }}"
            );
            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .ok()?;
            let b64 = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if b64.is_empty() {
                None
            } else {
                Some(format!("data:image/png;base64,{b64}"))
            }
        })
        .await
        .ok()
        .flatten()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = exe_path;
        None
    }
}

/// Escanea bibliotecas instaladas (Steam, Epic Games, Heroic, Lutris) en el sistema actual.
#[tauri::command]
pub async fn scan_game_libraries() -> Result<Vec<DiscoveredGame>, String> {
    tokio::task::spawn_blocking(scan_installed_libraries)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Debug, Serialize)]
pub struct OptiScalerLogPayload {
    pub exists: bool,
    pub log_path: PathBuf,
    pub content: String,
    pub size_bytes: u64,
    pub modified_unix_secs: Option<u64>,
    pub truncated: bool,
}

/// Lee `OptiScaler.log` desde la carpeta del ejecutable (o resuelve la carpeta destino si se pasa `game_root`).
#[tauri::command]
pub async fn read_optiscaler_log(target_dir: PathBuf) -> Result<OptiScalerLogPayload, String> {
    tokio::task::spawn_blocking(move || -> Result<OptiScalerLogPayload, String> {
        let base = normalize_game_root(target_dir);
        let mut resolved_dir = base.clone();

        // 1. Buscar OptiScaler.log directamente en `base` (case-insensitive)
        let mut found_log = find_file_in_dir_case_insensitive(&resolved_dir, "OptiScaler.log")
            .ok()
            .flatten();

        // 2. Si no está en `base`, intentar resolver `target_install_dir` (ej. Binaries/Win64)
        if found_log.is_none() {
            if let Ok(scan) = scan_game_directory(&base) {
                resolved_dir = scan.target_install_dir;
                found_log = find_file_in_dir_case_insensitive(&resolved_dir, "OptiScaler.log")
                    .ok()
                    .flatten();
            }
        }

        let Some(log_path) = found_log else {
            return Ok(OptiScalerLogPayload {
                exists: false,
                log_path: resolved_dir.join("OptiScaler.log"),
                content: String::new(),
                size_bytes: 0,
                modified_unix_secs: None,
                truncated: false,
            });
        };

        let meta = std::fs::metadata(&log_path).map_err(|e| e.to_string())?;
        let size_bytes = meta.len();
        let modified_unix_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());

        const MAX_LOG_BYTES: usize = 2 * 1024 * 1024; // 2 MB tail cap to keep UI snappy
        let raw_bytes = std::fs::read(&log_path).map_err(|e| e.to_string())?;
        let (slice, truncated) = if raw_bytes.len() > MAX_LOG_BYTES {
            (&raw_bytes[raw_bytes.len() - MAX_LOG_BYTES..], true)
        } else {
            (&raw_bytes[..], false)
        };

        let content = String::from_utf8_lossy(slice).into_owned();
        Ok(OptiScalerLogPayload {
            exists: true,
            log_path,
            content,
            size_bytes,
            modified_unix_secs,
            truncated,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::sources::SourcesCatalog;

    #[test]
    fn maps_custom_mods_to_standard_optiscaler_v10_layout() {
        let catalog = SourcesCatalog::default_bundled().expect("bundled sources.json must parse");
        let empty = HashSet::new();

        let helix = catalog.get_component("helixsr-hlx").unwrap();
        assert_eq!(
            map_component_file_targets(
                helix,
                Path::new("helixsr-scaler/OptiScaler/custom/HLX FSR 4 Full/ffx/amd_fidelityfx_dx12.dll"),
                &empty,
                None,
                false,
            ),
            vec![PathBuf::from(
                "OptiScaler/custom/FSR 4.1.1 HLX/FFX/amd_fidelityfx_dx12.dll"
            )]
        );
        assert_eq!(
            map_component_file_targets(
                helix,
                Path::new("helixsr-scaler/OptiScaler/custom/HLX FSR 4/ffx_vk/amd_fidelityfx_vk.dll"),
                &empty,
                None,
                false,
            ),
            vec![PathBuf::from(
                "OptiScaler/custom/FSR 4.1.1VK HLX/ffx_vk/amd_fidelityfx_vk.dll"
            )]
        );
        assert_eq!(
            map_component_file_targets(helix, Path::new("helixsr.dll"), &empty, None, false),
            vec![PathBuf::from("OptiScaler/custom/DLSS 3.7 HLX/DLSS/helixsr.dll")]
        );
        assert_eq!(
            map_component_file_targets(
                helix,
                Path::new("helixsr-scaler/OptiScaler/custom/HelixSR-FG/dlssg/nvngx_dlssg.dll"),
                &empty,
                None,
                false,
            ),
            vec![PathBuf::from(
                "OptiScaler/custom/HelixSR-FG/dlssg/nvngx_dlssg.dll"
            )]
        );

        let ditto = catalog.get_component("dittosr").unwrap();
        assert_eq!(
            map_component_file_targets(
                ditto,
                Path::new("build/amd_fidelityfx_dx12.dll"),
                &empty,
                None,
                false,
            ),
            vec![PathBuf::from(
                "OptiScaler/custom/DittoSR/FFX/amd_fidelityfx_dx12.dll"
            )]
        );

        let noexcuse = catalog.get_component("noexcuse-fg").unwrap();
        assert_eq!(
            map_component_file_targets(
                noexcuse,
                Path::new("nvngx_dlssg.dll"),
                &empty,
                None,
                false,
            ),
            vec![
                PathBuf::from("OptiScaler/custom/NoExcuse-FG/dlssg/nvngx_dlssg.dll"),
                PathBuf::from("OptiScaler/custom/NoExcuse-FG/ffx_fg/nvngx_dlssg.dll"),
            ]
        );

        let xefg = catalog.get_component("dlssg_to_xefg").unwrap();
        assert_eq!(
            map_component_file_targets(
                xefg,
                Path::new("dlssg_to_xefg_intel_is_better.dll"),
                &empty,
                None,
                false,
            ),
            vec![PathBuf::from(
                "OptiScaler/custom/XeFG/dlssg/dlssg_to_xefg_intel_is_better.dll"
            )]
        );

        let anr = catalog.get_component("anr-fg").unwrap();
        assert_eq!(
            map_component_file_targets(
                anr,
                Path::new("nvngx_dlssg.dll"),
                &empty,
                None,
                false,
            ),
            vec![PathBuf::from(
                "OptiScaler/custom/Apex Neural Rendering FG/dlssg/nvngx_dlssg.dll"
            )]
        );
    }

    #[test]
    fn uninstall_cleans_all_standard_optiscaler_v10_custom_folders() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let game_dir = std::env::temp_dir().join(format!("optideck_custom_uninstall_{nanos}"));
        std::fs::create_dir_all(&game_dir).unwrap();
        std::fs::write(game_dir.join("Game.exe"), b"game").unwrap();

        let custom_paths = [
            "OptiScaler/custom/FSR 4.1.1 HLX/FFX/amd_fidelityfx_dx12.dll",
            "OptiScaler/custom/FSR 4.1.1VK HLX/ffx_vk/amd_fidelityfx_vk.dll",
            "OptiScaler/custom/DLSS 3.7 HLX/DLSS/helixsr.dll",
            "OptiScaler/custom/DLSS 3.7 HLX/DLSS/helixsr.ini",
            "OptiScaler/custom/DittoSR/FFX/amd_fidelityfx_dx12.dll",
            "OptiScaler/custom/HelixSR-FG/dlssg/nvngx_dlssg.dll",
            "OptiScaler/custom/NoExcuse-FG/dlssg/nvngx_dlssg.dll",
            "OptiScaler/custom/NoExcuse-FG/ffx_fg/nvngx_dlssg.dll",
            "OptiScaler/custom/XeFG/dlssg/dlssg_to_xefg_intel_is_better.dll",
            "OptiScaler/custom/Apex Neural Rendering FG/dlssg/nvngx_dlssg.dll",
        ];

        let mut files: Vec<BundleFileSpec> = vec![BundleFileSpec {
            relative_target_path: PathBuf::from("dxgi.dll"),
            payload: BundleFilePayload::InlineContent {
                content: "opti".to_string(),
            },
            component_id: Some("optiscaler".to_string()),
            component_version: Some("v10".to_string()),
        }];
        for p in custom_paths {
            files.push(BundleFileSpec {
                relative_target_path: PathBuf::from(p),
                payload: BundleFilePayload::InlineContent {
                    content: "mod".to_string(),
                },
                component_id: Some("custom".to_string()),
                component_version: Some("1.0".to_string()),
            });
        }

        let req = InstallBundleRequest {
            target_dir: game_dir.clone(),
            bundle_version: "v10".to_string(),
            preset_name: "Full Stack".to_string(),
            proxy_dll: "dxgi.dll".to_string(),
            profile_name: Some("MaxPerformanceFg".to_string()),
            components: vec![],
            files,
        };

        install_bundle(&req).expect("install must succeed");
        for p in custom_paths {
            assert!(game_dir.join(p).is_file(), "expected {p} to be installed");
        }

        uninstall_bundle(&game_dir).expect("uninstall must succeed");
        assert!(!game_dir.join("OptiScaler").exists());
        assert!(!game_dir.join("dxgi.dll").exists());
        assert!(game_dir.join("Game.exe").is_file());

        let _ = std::fs::remove_dir_all(&game_dir);
    }

    #[test]
    fn safe_ini_editing_preserves_unrelated_sections_and_comments() {
        let original = "; User custom OptiScaler.ini\n\
[Upscalers]\n\
Dx12Upscaler=fsr31\n\
Dx11Upscaler=xess\n\
\n\
[Sharpness]\n\
Shader=baba\n\
OverrideSharpness=false\n\
Sharpness=0.15\n\
\n\
[Spoofing]\n\
Dxgi=true\n\
StreamlineSpoofing=true\n\
\n\
[Menu]\n\
OverlayMenu=true\n\
ShowFps=false\n\
ShortcutKey=0x2D\n\
Theme=dark\n\
\n\
[CustomUserSection]\n\
MyCustomFlag=keep_me\n";

        let parsed = parse_quick_ini(original);
        assert!(parsed.overlay_menu);
        assert!(!parsed.show_fps);
        assert!(parsed.dxgi_spoof);
        assert!(!parsed.override_sharpness);
        assert!((parsed.sharpness - 0.15).abs() < 0.001);
        assert_eq!(parsed.shortcut_key, "0x2D");

        let next = QuickIniConfig {
            overlay_menu: false,
            show_fps: true,
            dxgi_spoof: false,
            override_sharpness: true,
            sharpness: 0.45,
            hdr_enabled: true,
            shortcut_key: "0x7B".to_string(),
            fps_cap: 120,
            dx12_upscaler: parsed.dx12_upscaler.clone(),
            fg_type: parsed.fg_type.clone(),
            streamline_spoofing: parsed.streamline_spoofing,
            load_asi_plugins: parsed.load_asi_plugins,
        };

        let updated = apply_quick_ini(original, &next);

        // Unrelated sections, comments and keys must remain completely intact
        assert!(updated.contains("; User custom OptiScaler.ini"));
        assert!(updated.contains("Dx12Upscaler=fsr31"));
        assert!(updated.contains("Dx11Upscaler=xess"));
        assert!(updated.contains("Shader=baba"));
        assert!(updated.contains("StreamlineSpoofing=true"));
        assert!(updated.contains("Theme=dark"));
        assert!(updated.contains("[CustomUserSection]"));
        assert!(updated.contains("MyCustomFlag=keep_me"));

        // Target keys must be updated accurately and round-trip cleanly
        let reparsed = parse_quick_ini(&updated);
        assert!(!reparsed.overlay_menu);
        assert!(reparsed.show_fps);
        assert!(!reparsed.dxgi_spoof);
        assert!(reparsed.override_sharpness);
        assert!((reparsed.sharpness - 0.45).abs() < 0.001);
        assert!(reparsed.hdr_enabled);
        assert_eq!(reparsed.shortcut_key, "0x7B");
        assert_eq!(reparsed.fps_cap, 120);
    }

    #[test]
    fn quick_ini_preserves_custom_dx12_upscaler_and_fg_type_values() {
        let original = "[Upscalers]\n\
Dx12Upscaler=CustomUpscalerV2\n\
\n\
[FrameGen]\n\
FGType=CustomExperimentalFG\n\
\n\
[Menu]\n\
ShowFps=false\n";

        let mut parsed = parse_quick_ini(original);
        assert_eq!(parsed.dx12_upscaler, "CustomUpscalerV2");
        assert_eq!(parsed.fg_type, "CustomExperimentalFG");

        // Modify an unrelated field and save
        parsed.show_fps = true;
        let updated = apply_quick_ini(original, &parsed);

        assert!(updated.contains("Dx12Upscaler=CustomUpscalerV2"));
        assert!(updated.contains("FGType=CustomExperimentalFG"));
        assert!(updated.contains("ShowFps=true"));
    }

    #[test]
    fn hot_swap_proxy_dll_preserves_clean_backups_and_updates_manifest() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let game_dir = std::env::temp_dir().join(format!("optideck_hotswap_proxy_{nanos}"));
        std::fs::create_dir_all(&game_dir).unwrap();
        std::fs::write(game_dir.join("Game.exe"), b"MZ").unwrap();
        std::fs::write(game_dir.join("winmm.dll"), b"ORIGINAL_GAME_WINMM").unwrap();

        let req = InstallBundleRequest {
            target_dir: game_dir.clone(),
            bundle_version: "v10".to_string(),
            preset_name: "Standard".to_string(),
            proxy_dll: "dxgi.dll".to_string(),
            profile_name: Some("BalancedQuality".to_string()),
            components: vec![],
            files: vec![BundleFileSpec {
                relative_target_path: PathBuf::from("dxgi.dll"),
                payload: BundleFilePayload::InlineContent {
                    content: "OPTISCALER_PROXY_BYTES".to_string(),
                },
                component_id: Some("optiscaler".to_string()),
                component_version: Some("v10".to_string()),
            }],
        };
        install_bundle(&req).unwrap();

        // Hot-swap dxgi.dll -> winmm.dll (must back up original winmm.dll)
        let summary = hot_swap_proxy_dll_in(&game_dir, "winmm.dll").unwrap();
        assert_eq!(summary.proxy_dll, "winmm.dll");
        assert!(!game_dir.join("dxgi.dll").exists());
        assert_eq!(
            std::fs::read(game_dir.join("winmm.dll")).unwrap(),
            b"OPTISCALER_PROXY_BYTES"
        );
        assert_eq!(
            std::fs::read(game_dir.join(BACKUP_DIR_NAME).join("winmm.dll")).unwrap(),
            b"ORIGINAL_GAME_WINMM"
        );

        // Hot-swap winmm.dll -> version.dll (must restore original winmm.dll!)
        let summary2 = hot_swap_proxy_dll_in(&game_dir, "version.dll").unwrap();
        assert_eq!(summary2.proxy_dll, "version.dll");
        assert_eq!(
            std::fs::read(game_dir.join("winmm.dll")).unwrap(),
            b"ORIGINAL_GAME_WINMM"
        );
        assert_eq!(
            std::fs::read(game_dir.join("version.dll")).unwrap(),
            b"OPTISCALER_PROXY_BYTES"
        );

        uninstall_bundle(&game_dir).unwrap();
        assert!(!game_dir.join("version.dll").exists());
        assert_eq!(
            std::fs::read(game_dir.join("winmm.dll")).unwrap(),
            b"ORIGINAL_GAME_WINMM"
        );

        let _ = std::fs::remove_dir_all(&game_dir);
    }

    #[test]
    fn game_exe_override_persists_and_preserves_dll_install_dir() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("optideck_exe_override_{nanos}"));
        let game_dir = root.join("MyGame");
        let bin_dir = game_dir.join("Binaries").join("Win64");
        let other_dir = root.join("OtherGame");
        std::fs::create_dir_all(&bin_dir).unwrap();
        std::fs::create_dir_all(&other_dir).unwrap();

        let auto_exe = bin_dir.join("vodka.exe");
        let launcher_exe = game_dir.join("LAUNCHER.exe");
        let outside_exe = other_dir.join("Outside.exe");
        std::fs::write(&auto_exe, vec![0u8; 4096]).unwrap();
        std::fs::write(&launcher_exe, vec![0u8; 1024]).unwrap();
        std::fs::write(&outside_exe, vec![0u8; 1024]).unwrap();

        let overrides_file = root.join("game_exe_overrides.json");

        // Reject exe outside game_root
        assert!(set_game_exe_override_in(&overrides_file, &game_dir, Some(&outside_exe)).is_err());

        // Save valid override inside game_root
        let saved = set_game_exe_override_in(&overrides_file, &game_dir, Some(&launcher_exe))
            .expect("override should persist");
        assert_eq!(saved.as_deref(), Some(launcher_exe.as_path()));

        // Apply to scan report: primary_exe updates to LAUNCHER.exe, target_install_dir stays Binaries/Win64
        let mut report = scan_game_directory(&game_dir).unwrap();
        let original_target_dir = report.target_install_dir.clone();
        assert_eq!(report.primary_exe.file_name, "vodka.exe");

        let applied = apply_exe_override_to_report(&mut report, &overrides_file);
        assert!(applied);
        assert_eq!(report.primary_exe.file_name, "LAUNCHER.exe");
        assert_eq!(report.primary_exe.exe_path, launcher_exe);
        assert_eq!(report.target_install_dir, original_target_dir);

        // Reset override
        set_game_exe_override_in(&overrides_file, &game_dir, None).unwrap();
        let mut fresh_report = scan_game_directory(&game_dir).unwrap();
        assert!(!apply_exe_override_to_report(&mut fresh_report, &overrides_file));
        assert_eq!(fresh_report.primary_exe.file_name, "vodka.exe");

        let _ = std::fs::remove_dir_all(&root);
    }
}
