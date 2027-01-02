use crate::commands::catalog_cmds::AppState;
use crate::commands::log::{emit_log, emit_log_i18n};
use crate::core::downloader::{
    select_best_asset, CacheCleanupSummary, CacheManifest, CachedPackageEntry, DownloadError,
    PackageDownloader, SyncStatus,
};
use crate::core::paths::{sanitize_path_segment, AppPaths, AppSettings};
use crate::core::sources::{SourceType, SourcesCatalog};
use serde::Serialize;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize)]
pub struct RemoteReleaseInfo {
    pub tag_name: String,
    pub size_bytes: u64,
    pub release_notes: Option<String>,
    pub release_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CacheStatusPayload {
    /// "up_to_date" | "update_available" | "unknown"
    pub state: String,
    pub pending: Vec<String>,
    pub unreachable: Vec<String>,
    pub remote_versions: HashMap<String, RemoteReleaseInfo>,
    pub rate_limit_reset_minutes: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct UpdateCacheSummary {
    pub downloaded: usize,
    pub skipped: usize,
    pub failed: usize,
    pub rate_limit_reset_minutes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CacheDownloadProgressEvent {
    pub component_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct LocalImportSummary {
    pub imported_ids: Vec<String>,
    pub total_bytes: u64,
}

#[tauri::command]
pub async fn check_cache_status(
    state: tauri::State<'_, AppState>,
) -> Result<CacheStatusPayload, String> {
    let custom = state.custom_sources_path.lock().await.clone();
    let handle = tauri::async_runtime::spawn(Box::pin(run_check_cache_status(custom)));
    match handle.await {
        Ok(res) => res,
        Err(join_err) => Err(format!(
            "Error interno (panic) comprobando la caché: {join_err}. Detalles en crash.log"
        )),
    }
}

async fn run_check_cache_status(custom: Option<PathBuf>) -> Result<CacheStatusPayload, String> {
    let (catalog, _) = SourcesCatalog::load_merged(custom)
        .await
        .map_err(|e| e.to_string())?;
    let downloader = PackageDownloader::new(None).map_err(|e| e.to_string())?;
    let manifest = CacheManifest::load_or_default(&downloader.paths().cache_manifest_file)
        .await
        .map_err(|e| e.to_string())?;

    let mut pending = Vec::new();
    let mut unreachable = Vec::new();
    let mut remote_versions = HashMap::new();
    let mut rate_limit_reset_minutes: Option<u64> = None;
    let mut resolved = 0usize;

    for comp in catalog
        .components
        .iter()
        .filter(|c| c.enabled && c.source_type == SourceType::GitHub)
    {
        let Some(gh) = downloader.effective_github(comp) else {
            continue;
        };
        match downloader.fetch_target_release(comp).await {
            Ok(rel) => match select_best_asset(&rel.assets, &gh.asset_filter) {
                Some(asset) => {
                    resolved += 1;
                    let release_notes = rel
                        .body
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                    let release_url = Some(rel.html_url.trim())
                        .filter(|u| !u.is_empty())
                        .map(str::to_string);
                    remote_versions.insert(
                        comp.id.clone(),
                        RemoteReleaseInfo {
                            tag_name: rel.tag_name.clone(),
                            size_bytes: asset.size,
                            release_notes,
                            release_url,
                        },
                    );
                    let up_to_date = manifest
                        .entries
                        .get(&comp.id)
                        .map(|e| {
                            e.tag_name == rel.tag_name
                                && e.repo.eq_ignore_ascii_case(&gh.repo)
                                && e.local_path.exists()
                        })
                        .unwrap_or(false);
                    if !up_to_date {
                        pending.push(comp.name.clone());
                    }
                }
                None => unreachable.push(format!("{}: sin asset compatible", comp.name)),
            },
            Err(DownloadError::RateLimited { reset_minutes }) => {
                rate_limit_reset_minutes = Some(reset_minutes);
                break;
            }
            Err(e) => unreachable.push(format!("{}: {}", comp.name, e)),
        }
    }

    let state_str = if resolved == 0 {
        "unknown"
    } else if !pending.is_empty() {
        "update_available"
    } else if rate_limit_reset_minutes.is_some() {
        "unknown"
    } else {
        "up_to_date"
    };

    Ok(CacheStatusPayload {
        state: state_str.to_string(),
        pending,
        unreachable,
        remote_versions,
        rate_limit_reset_minutes,
    })
}

/// Descarga/actualiza únicamente los `component_ids` seleccionados (o todos los de GitHub si es `None`),
/// emitiendo eventos `cache-download-progress` cada ~500 ms.
#[tauri::command]
pub async fn update_cache(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    component_ids: Option<Vec<String>>,
) -> Result<UpdateCacheSummary, String> {
    let custom = state.custom_sources_path.lock().await.clone();
    let (catalog, _) = SourcesCatalog::load_merged(custom).await.map_err(|e| {
        let msg = format!("No se pudo cargar sources.json: {e}");
        emit_log(&app, "error", msg.clone());
        msg
    })?;

    let app_task = app.clone();
    let handle =
        tauri::async_runtime::spawn(Box::pin(run_update(app_task, catalog, component_ids)));
    match handle.await {
        Ok(Ok(summary)) => Ok(summary),
        Ok(Err(msg)) => {
            emit_log(&app, "error", msg.clone());
            Err(msg)
        }
        Err(join_err) => {
            let msg = format!(
                "Error interno (panic) al actualizar la caché: {join_err}. Detalles en crash.log"
            );
            emit_log(&app, "error", msg.clone());
            Err(msg)
        }
    }
}

async fn run_update(
    app: AppHandle,
    catalog: SourcesCatalog,
    component_ids: Option<Vec<String>>,
) -> Result<UpdateCacheSummary, String> {
    let downloader = PackageDownloader::new(None)
        .map_err(|e| format!("No se pudo inicializar el cliente HTTP/caché: {e}"))?;
    emit_log_i18n(
        &app,
        "info",
        "cache_dir",
        json!({ "path": downloader.paths().cache_dir.display().to_string() }),
        format!("Directorio de caché: {}", downloader.paths().cache_dir.display()),
    );

    let filter_set: Option<HashSet<String>> = component_ids
        .map(|ids| ids.into_iter().map(|s| s.to_ascii_lowercase()).collect());

    let mut summary = UpdateCacheSummary {
        downloaded: 0,
        skipped: 0,
        failed: 0,
        rate_limit_reset_minutes: None,
    };

    for comp in catalog
        .components
        .iter()
        .filter(|c| c.enabled && c.source_type == SourceType::GitHub)
    {
        if let Some(wanted) = &filter_set {
            if !wanted.contains(&comp.id.to_ascii_lowercase()) {
                continue;
            }
        }

        let repo_label = downloader
            .effective_github(comp)
            .map(|g| g.repo)
            .unwrap_or_else(|| "github".to_string());
        emit_log_i18n(
            &app,
            "info",
            "checking_comp",
            json!({ "name": comp.name, "repo": repo_label }),
            format!("Comprobando {} ({repo_label})...", comp.name),
        );

        let comp_id = comp.id.clone();
        let app_ref = app.clone();
        let progress_cb = move |downloaded_bytes: u64, total_bytes: u64| {
            let _ = app_ref.emit(
                "cache-download-progress",
                CacheDownloadProgressEvent {
                    component_id: comp_id.clone(),
                    downloaded_bytes,
                    total_bytes,
                },
            );
        };

        match downloader
            .sync_component_with_progress(comp, false, &progress_cb)
            .await
        {
            Ok(outcome) => match outcome.status {
                SyncStatus::Downloaded => {
                    summary.downloaded += 1;
                    emit_log_i18n(
                        &app,
                        "success",
                        "downloaded_comp",
                        json!({ "name": comp.name, "tag": outcome.tag_name, "asset": outcome.asset_name }),
                        format!("Descargado {} {} ({})", comp.name, outcome.tag_name, outcome.asset_name),
                    );
                }
                SyncStatus::SkippedUpToDate => {
                    summary.skipped += 1;
                    emit_log_i18n(
                        &app,
                        "info",
                        "up_to_date_comp",
                        json!({ "name": comp.name, "tag": outcome.tag_name }),
                        format!("{} ya está al día ({})", comp.name, outcome.tag_name),
                    );
                }
            },
            Err(DownloadError::RateLimited { reset_minutes }) => {
                summary.rate_limit_reset_minutes = Some(reset_minutes);
                emit_log_i18n(
                    &app,
                    "warn",
                    "rate_limited",
                    json!({ "minutes": reset_minutes }),
                    format!("Límite de consultas de GitHub alcanzado (60/h). Espera ~{reset_minutes} min o añade un GitHub Token."),
                );
                break;
            }
            Err(e) => {
                summary.failed += 1;
                emit_log(&app, "error", format!("{}: {}", comp.name, e));
            }
        }
    }

    emit_log_i18n(
        &app,
        if summary.failed == 0 && summary.rate_limit_reset_minutes.is_none() {
            "success"
        } else {
            "warn"
        },
        "cache_summary",
        json!({
            "downloaded": summary.downloaded,
            "skipped": summary.skipped,
            "failed": summary.failed
        }),
        format!(
            "Caché actualizada: {} descargados, {} sin cambios, {} con error",
            summary.downloaded, summary.skipped, summary.failed
        ),
    );
    Ok(summary)
}

/// Devuelve las preferencias persistidas en `settings.json` (idioma, carpeta de caché y token).
#[tauri::command]
pub fn get_app_settings() -> AppSettings {
    AppPaths::load_settings()
}

/// Guarda el idioma (`"es"` o `"en"`) en `settings.json`.
#[tauri::command]
pub fn set_app_language(language: String) -> Result<String, String> {
    AppPaths::save_language(&language).map_err(|e| e.to_string())
}

/// Importa un `OptiScaler.dll` custom (ej. build dev / Frankestein) a la caché y lo activa como override.
#[tauri::command]
pub fn import_custom_optiscaler_dll(app: AppHandle, dll_path: PathBuf) -> Result<PathBuf, String> {
    if !dll_path.is_file() {
        return Err(format!("No se encontró el archivo '{}'.", dll_path.display()));
    }
    let ext = dll_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "dll" {
        return Err("Selecciona un archivo .dll válido (OptiScaler.dll).".to_string());
    }

    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let dest_dir = paths.packages_cache_dir.join("optiscaler-custom");
    std::fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let dest_file = dest_dir.join("OptiScaler.dll");
    let bytes = std::fs::copy(&dll_path, &dest_file).map_err(|e| e.to_string())?;

    AppPaths::save_custom_optiscaler_dll(Some(dest_file.clone())).map_err(|e| e.to_string())?;
    emit_log_i18n(
        &app,
        "success",
        "custom_opti_saved",
        json!({
            "name": dll_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "OptiScaler.dll".to_string()),
            "mb": format!("{:.1}", bytes as f64 / (1024.0 * 1024.0))
        }),
        format!(
            "OptiScaler.dll custom importado ({:.1} MB). Se usará al instalar y exportar.",
            bytes as f64 / (1024.0 * 1024.0)
        ),
    );
    Ok(dest_file)
}

/// Desactiva el `OptiScaler.dll` custom para volver a usar la Nightly oficial de GitHub.
#[tauri::command]
pub fn clear_custom_optiscaler_dll(app: AppHandle) -> Result<(), String> {
    AppPaths::save_custom_optiscaler_dll(None).map_err(|e| e.to_string())?;
    emit_log_i18n(
        &app,
        "info",
        "custom_opti_cleared",
        json!({}),
        "OptiScaler.dll custom desactivado; se usará la Nightly oficial.",
    );
    Ok(())
}

/// Selecciona el canal/fuente activo de OptiScaler definido en `sources.json`
/// (desactivando el override de `OptiScaler.dll` custom local si estaba activo).
#[tauri::command]
pub async fn set_optiscaler_channel(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    channel_id: Option<String>,
) -> Result<Option<String>, String> {
    let custom = state.custom_sources_path.lock().await.clone();
    let (catalog, _) = SourcesCatalog::load_or_init(custom)
        .await
        .map_err(|e| e.to_string())?;

    let cleaned = channel_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let (resolved_label, resolved_repo) = if let Some(ref cid) = cleaned {
        let opti = catalog
            .get_component("optiscaler")
            .and_then(|c| c.github.as_ref())
            .ok_or_else(|| "Componente OptiScaler no encontrado en sources.json".to_string())?;
        let ch = opti
            .channels
            .iter()
            .find(|c| c.id.eq_ignore_ascii_case(cid))
            .ok_or_else(|| format!("Canal de OptiScaler desconocido: '{cid}'"))?;
        (ch.label.clone(), ch.repo.clone())
    } else {
        let default_repo = catalog
            .get_component("optiscaler")
            .and_then(|c| c.github.as_ref())
            .map(|g| g.repo.clone())
            .unwrap_or_else(|| "optiscaler/OptiScaler-nightly".to_string());
        ("Official Nightly".to_string(), default_repo)
    };

    let saved = AppPaths::save_optiscaler_channel(cleaned).map_err(|e| e.to_string())?;
    AppPaths::save_custom_optiscaler_dll(None).map_err(|e| e.to_string())?;

    emit_log_i18n(
        &app,
        "info",
        "opti_channel_changed",
        json!({ "label": resolved_label, "repo": resolved_repo }),
        format!("Canal de OptiScaler cambiado a {resolved_label} ({resolved_repo})."),
    );

    Ok(saved)
}

/// Guarda o elimina (`None`/vacío) el GitHub Token (PAT) en `settings.json`.
#[tauri::command]
pub fn set_github_token(app: AppHandle, token: Option<String>) -> Result<bool, String> {
    let has_token = AppPaths::save_github_token(token).map_err(|e| e.to_string())?;
    emit_log_i18n(
        &app,
        "success",
        if has_token { "token_saved" } else { "token_cleared" },
        json!({}),
        if has_token {
            "GitHub Token guardado (límite ampliado a 5,000 req/h)."
        } else {
            "GitHub Token eliminado."
        },
    );
    Ok(has_token)
}

/// Guarda una carpeta personalizada para descargas/caché en `settings.json` (o `None` para volver al valor por defecto).
#[tauri::command]
pub fn set_cache_directory(app: AppHandle, path: Option<PathBuf>) -> Result<PathBuf, String> {
    let resolved = AppPaths::save_custom_cache_dir(path).map_err(|e| e.to_string())?;
    emit_log_i18n(
        &app,
        "success",
        "cache_dir_updated",
        json!({ "path": resolved.cache_dir.display().to_string() }),
        format!("Carpeta de caché actualizada: {}", resolved.cache_dir.display()),
    );
    Ok(resolved.cache_dir)
}

/// Elimina archivos temporales (`.part`, `.tmp`, `staging/`) y versiones antiguas en caché
/// que no correspondan a la última versión registrada en `cache_manifest.json`.
#[tauri::command]
pub async fn cleanup_cache(app: AppHandle) -> Result<CacheCleanupSummary, String> {
    let downloader = PackageDownloader::new(None).map_err(|e| e.to_string())?;
    let summary = downloader
        .cleanup_cache()
        .await
        .map_err(|e| e.to_string())?;
    emit_log_i18n(
        &app,
        if summary.removed_files > 0 || summary.removed_dirs > 0 {
            "success"
        } else {
            "info"
        },
        "cache_cleaned",
        json!({
            "files": summary.removed_files,
            "dirs": summary.removed_dirs,
            "mb": format!("{:.1}", summary.freed_bytes as f64 / (1024.0 * 1024.0))
        }),
        format!(
            "Limpieza de caché completada: {} archivos y {} carpetas eliminados ({:.1} MB liberados).",
            summary.removed_files,
            summary.removed_dirs,
            summary.freed_bytes as f64 / (1024.0 * 1024.0)
        ),
    );
    Ok(summary)
}

/// Elimina un componente específico de la caché local para liberar espacio.
#[tauri::command]
pub async fn delete_cached_component(
    app: AppHandle,
    component_id: String,
) -> Result<u64, String> {
    let downloader = PackageDownloader::new(None).map_err(|e| e.to_string())?;
    let freed = downloader
        .remove_from_cache(&component_id)
        .await
        .map_err(|e| e.to_string())?;
    emit_log_i18n(
        &app,
        "info",
        "cache_deleted",
        json!({ "id": component_id, "mb": format!("{:.1}", freed as f64 / (1024.0 * 1024.0)) }),
        format!(
            "Eliminado '{}' de la caché local ({:.1} MB liberados).",
            component_id,
            freed as f64 / (1024.0 * 1024.0)
        ),
    );
    Ok(freed)
}

/// Importa mods locales opcionales (ej. desde `OptiScaler Frankestein/OptiScaler/custom/`)
/// copiándolos a la caché local de OptiManager y registrándolos en `cache_manifest.json`.
#[tauri::command]
pub async fn import_local_mods_folder(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    folder_path: PathBuf,
) -> Result<LocalImportSummary, String> {
    let custom = state.custom_sources_path.lock().await.clone();
    let (catalog, _) = SourcesCatalog::load_merged(custom)
        .await
        .map_err(|e| e.to_string())?;
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    paths.ensure_dirs().await.map_err(|e| e.to_string())?;

    let mut manifest = CacheManifest::load_or_default(&paths.cache_manifest_file)
        .await
        .map_err(|e| e.to_string())?;

    let imported =
        tokio::task::spawn_blocking(move || -> Result<(CacheManifest, LocalImportSummary), String> {
            if !folder_path.exists() || !folder_path.is_dir() {
                return Err(format!("La carpeta '{}' no existe.", folder_path.display()));
            }

            let mut imported_ids = Vec::new();
            let mut total_bytes = 0u64;
            let now_unix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();

            for comp in catalog.components.iter().filter(|c| c.enabled) {
                let Some(local_cfg) = &comp.local_import else {
                    continue;
                };

                let matched_path =
                    find_local_match(&folder_path, &local_cfg.folder_hints, &local_cfg.file_hints);
                let Some(src) = matched_path else {
                    continue;
                };

                let comp_root = paths
                    .packages_cache_dir
                    .join(sanitize_path_segment(&comp.id));
                let cache_dest = comp_root.join("local");
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos();
                let staging_dest =
                    comp_root.join(format!("local.tmp.{}.{nanos}", std::process::id()));
                std::fs::create_dir_all(&staging_dest).map_err(|e| e.to_string())?;

                let copy_res: Result<(Option<String>, u64, String), String> = if src.is_dir() {
                    copy_dir_recursive(&src, &staging_dest).map(|b| {
                        let name = src
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| comp.id.clone());
                        (None, b, name)
                    })
                } else {
                    let fname = src
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| format!("{}.dll", comp.id));
                    let dest_file = staging_dest.join(&fname);
                    std::fs::copy(&src, &dest_file)
                        .map(|b| (Some(fname.clone()), b, fname))
                        .map_err(|e| e.to_string())
                };

                let (single_file_name, bytes, asset_label) = match copy_res {
                    Ok(v) => v,
                    Err(err) => {
                        let _ = std::fs::remove_dir_all(&staging_dest);
                        return Err(err);
                    }
                };

                let old_dest = comp_root.join(format!("local.old.{}.{nanos}", std::process::id()));
                let had_old = if cache_dest.exists() {
                    if old_dest.exists() {
                        let _ = std::fs::remove_dir_all(&old_dest);
                    }
                    std::fs::rename(&cache_dest, &old_dest).map_err(|e| {
                        let _ = std::fs::remove_dir_all(&staging_dest);
                        e.to_string()
                    })?;
                    true
                } else {
                    false
                };

                if let Err(err) = std::fs::rename(&staging_dest, &cache_dest) {
                    if had_old {
                        let _ = std::fs::rename(&old_dest, &cache_dest);
                    }
                    let _ = std::fs::remove_dir_all(&staging_dest);
                    return Err(err.to_string());
                }
                if had_old {
                    let _ = std::fs::remove_dir_all(&old_dest);
                }

                let stored_path = match single_file_name {
                    Some(fname) => cache_dest.join(fname),
                    None => cache_dest.clone(),
                };

                emit_log(
                    &app,
                    "success",
                    format!(
                        "Importado local: {} ({:.2} MB)",
                        comp.name,
                        bytes as f64 / (1024.0 * 1024.0)
                    ),
                );

                manifest.entries.insert(
                    comp.id.clone(),
                    CachedPackageEntry {
                        component_id: comp.id.clone(),
                        repo: "local".to_string(),
                        tag_name: "local".to_string(),
                        release_name: Some("Importación local".to_string()),
                        prerelease: false,
                        asset_id: 0,
                        asset_name: asset_label,
                        local_path: stored_path,
                        size_bytes: bytes,
                        sha256: String::new(),
                        cached_at_unix_secs: now_unix,
                    },
                );

                imported_ids.push(comp.id.clone());
                total_bytes += bytes;
            }

            if imported_ids.is_empty() {
                emit_log(
                    &app,
                    "warn",
                    format!("No se reconocieron mods locales en {}", folder_path.display()),
                );
            }

            Ok((
                manifest,
                LocalImportSummary {
                    imported_ids,
                    total_bytes,
                },
            ))
        })
        .await
        .map_err(|e| e.to_string())??;

    imported
        .0
        .save(&paths.cache_manifest_file)
        .await
        .map_err(|e| e.to_string())?;

    Ok(imported.1)
}

fn find_local_match(root: &Path, folder_hints: &[String], file_hints: &[String]) -> Option<PathBuf> {
    let folder_lowers: Vec<String> = folder_hints.iter().map(|s| s.to_ascii_lowercase()).collect();
    let file_lowers: Vec<String> = file_hints.iter().map(|s| s.to_ascii_lowercase()).collect();

    if !folder_lowers.is_empty() {
        for entry in WalkDir::new(root)
            .max_depth(4)
            .into_iter()
            .filter_map(Result::ok)
        {
            if entry.file_type().is_dir() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if folder_lowers.iter().any(|h| *h == name) {
                    return Some(entry.into_path());
                }
            }
        }
    }

    if !file_lowers.is_empty() {
        for entry in WalkDir::new(root)
            .max_depth(4)
            .into_iter()
            .filter_map(Result::ok)
        {
            if entry.file_type().is_file() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if file_lowers.iter().any(|h| *h == name) {
                    return Some(entry.into_path());
                }
            }
        }
    }

    None
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<u64, String> {
    let mut total = 0u64;
    for entry in WalkDir::new(src).into_iter().filter_map(Result::ok) {
        let rel = entry
            .path()
            .strip_prefix(src)
            .map_err(|e| e.to_string())?;
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        } else if entry.file_type().is_file() {
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            total += std::fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(total)
}
