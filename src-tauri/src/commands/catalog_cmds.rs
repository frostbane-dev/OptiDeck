use crate::commands::log::emit_log_i18n;
use crate::core::downloader::{CacheOverview, DownloadOutcome, PackageDownloader};
use crate::core::paths::AppPaths;
use crate::core::sources::{
    build_custom_mod_component, load_custom_mods, merge_imported_custom_mods, save_custom_mods,
    CustomModInput, CustomModsImportSummary, SourcesCatalog,
};
use serde::Serialize;
use serde_json::json;
use std::path::PathBuf;
use tauri::AppHandle;
use tokio::sync::Mutex;

/// Estado compartido del backend Tauri para recordar si el usuario abrió un `sources.json` personalizado.
#[derive(Default)]
pub struct AppState {
    pub custom_sources_path: Mutex<Option<PathBuf>>,
}

#[derive(Debug, Serialize)]
pub struct CatalogViewPayload {
    pub catalog: SourcesCatalog,
    pub sources_path: PathBuf,
    pub cache: CacheOverview,
}

async fn build_view_payload(custom_path: Option<PathBuf>) -> Result<CatalogViewPayload, String> {
    let (catalog, sources_path) = SourcesCatalog::load_merged(custom_path)
        .await
        .map_err(|e| e.to_string())?;

    let downloader = PackageDownloader::new(None).map_err(|e| e.to_string())?;
    let cache = downloader
        .inspect_cache(&catalog)
        .await
        .map_err(|e| e.to_string())?;

    Ok(CatalogViewPayload {
        catalog,
        sources_path,
        cache,
    })
}

#[tauri::command]
pub async fn get_catalog_view(
    state: tauri::State<'_, AppState>,
) -> Result<CatalogViewPayload, String> {
    let custom = state.custom_sources_path.lock().await.clone();
    build_view_payload(custom).await
}

#[tauri::command]
pub async fn set_custom_sources_file(
    path: PathBuf,
    state: tauri::State<'_, AppState>,
) -> Result<CatalogViewPayload, String> {
    // Validar primero que el archivo exista y sea un sources.json válido
    let _ = SourcesCatalog::load_from_path(&path)
        .await
        .map_err(|e| e.to_string())?;

    {
        let mut guard = state.custom_sources_path.lock().await;
        *guard = Some(path.clone());
    }

    build_view_payload(Some(path)).await
}

#[tauri::command]
pub async fn update_component_repo(
    component_id: String,
    new_repo: String,
    state: tauri::State<'_, AppState>,
) -> Result<CatalogViewPayload, String> {
    let custom = state.custom_sources_path.lock().await.clone();
    let (mut catalog, sources_path) = SourcesCatalog::load_or_init(custom)
        .await
        .map_err(|e| e.to_string())?;

    catalog
        .set_component_repo(&component_id, new_repo)
        .map_err(|e| e.to_string())?;
    catalog
        .save_to_path(&sources_path)
        .await
        .map_err(|e| e.to_string())?;

    build_view_payload(Some(sources_path)).await
}

#[tauri::command]
pub async fn add_custom_mod(
    app: AppHandle,
    input: CustomModInput,
    state: tauri::State<'_, AppState>,
) -> Result<CatalogViewPayload, String> {
    let custom_sources = state.custom_sources_path.lock().await.clone();
    let (merged_catalog, sources_path) = SourcesCatalog::load_merged(custom_sources)
        .await
        .map_err(|e| e.to_string())?;

    let new_comp = build_custom_mod_component(&input, &merged_catalog.components)
        .map_err(|e| e.to_string())?;

    let app_paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    app_paths.ensure_dirs().await.map_err(|e| e.to_string())?;

    let mut custom_mods = load_custom_mods(&app_paths.custom_mods_file)
        .await
        .map_err(|e| e.to_string())?;
    let repo_label = new_comp
        .github
        .as_ref()
        .map(|g| g.repo.clone())
        .unwrap_or_default();
    let comp_name = new_comp.name.clone();
    custom_mods.push(new_comp);
    save_custom_mods(&app_paths.custom_mods_file, &custom_mods)
        .await
        .map_err(|e| e.to_string())?;

    emit_log_i18n(
        &app,
        "success",
        "custom_mod_added",
        json!({ "name": comp_name, "repo": repo_label }),
        format!("Mod personalizado añadido: {comp_name} ({repo_label})."),
    );

    build_view_payload(Some(sources_path)).await
}

#[tauri::command]
pub async fn remove_custom_mod(
    app: AppHandle,
    component_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<CatalogViewPayload, String> {
    let app_paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let mut custom_mods = load_custom_mods(&app_paths.custom_mods_file)
        .await
        .map_err(|e| e.to_string())?;

    let Some(pos) = custom_mods
        .iter()
        .position(|c| c.id.eq_ignore_ascii_case(&component_id))
    else {
        return Err(format!(
            "No se puede eliminar '{}': solo los mods añadidos por el usuario pueden eliminarse.",
            component_id
        ));
    };

    let removed = custom_mods.remove(pos);
    save_custom_mods(&app_paths.custom_mods_file, &custom_mods)
        .await
        .map_err(|e| e.to_string())?;

    // Limpiar también cualquier archivo en caché de este mod personalizado (best-effort)
    if let Ok(downloader) = PackageDownloader::new(None) {
        let _ = downloader.remove_from_cache(&removed.id).await;
    }

    emit_log_i18n(
        &app,
        "info",
        "custom_mod_removed",
        json!({ "name": removed.name }),
        format!("Mod personalizado eliminado: {}.", removed.name),
    );

    let custom_sources = state.custom_sources_path.lock().await.clone();
    build_view_payload(custom_sources).await
}

#[derive(Debug, Serialize)]
pub struct ImportCustomModsPayload {
    pub summary: CustomModsImportSummary,
    pub view: CatalogViewPayload,
}

#[tauri::command]
pub async fn export_custom_mods(app: AppHandle, dest_path: PathBuf) -> Result<usize, String> {
    let app_paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let custom_mods = load_custom_mods(&app_paths.custom_mods_file)
        .await
        .map_err(|e| e.to_string())?;
    save_custom_mods(&dest_path, &custom_mods)
        .await
        .map_err(|e| e.to_string())?;

    emit_log_i18n(
        &app,
        "success",
        "custom_mods_exported",
        json!({ "count": custom_mods.len(), "path": dest_path.display().to_string() }),
        format!(
            "Exportados {} mods personalizados en {}.",
            custom_mods.len(),
            dest_path.display()
        ),
    );
    Ok(custom_mods.len())
}

#[tauri::command]
pub async fn import_custom_mods(
    app: AppHandle,
    source_path: PathBuf,
    state: tauri::State<'_, AppState>,
) -> Result<ImportCustomModsPayload, String> {
    if !source_path.is_file() {
        return Err(format!("No se encontró el archivo '{}'.", source_path.display()));
    }
    let incoming = load_custom_mods(&source_path)
        .await
        .map_err(|e| e.to_string())?;

    let custom_sources = state.custom_sources_path.lock().await.clone();
    let (base_catalog, sources_path) = SourcesCatalog::load_or_init(custom_sources)
        .await
        .map_err(|e| e.to_string())?;

    let app_paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    app_paths.ensure_dirs().await.map_err(|e| e.to_string())?;

    let mut custom_mods = load_custom_mods(&app_paths.custom_mods_file)
        .await
        .map_err(|e| e.to_string())?;

    let summary =
        merge_imported_custom_mods(&base_catalog.components, &mut custom_mods, incoming);

    if summary.imported > 0 {
        save_custom_mods(&app_paths.custom_mods_file, &custom_mods)
            .await
            .map_err(|e| e.to_string())?;
    }

    emit_log_i18n(
        &app,
        if summary.imported > 0 { "success" } else { "info" },
        "custom_mods_imported",
        json!({
            "imported": summary.imported,
            "duplicates": summary.skipped_duplicates,
            "invalid": summary.skipped_invalid
        }),
        format!(
            "Importación de custom_mods.json: {} añadidos, {} duplicados omitidos, {} inválidos.",
            summary.imported, summary.skipped_duplicates, summary.skipped_invalid
        ),
    );

    let view = build_view_payload(Some(sources_path)).await?;
    Ok(ImportCustomModsPayload { summary, view })
}

#[tauri::command]
pub async fn sync_component(
    component_id: String,
    force_redownload: bool,
    state: tauri::State<'_, AppState>,
) -> Result<DownloadOutcome, String> {
    let custom = state.custom_sources_path.lock().await.clone();
    let (catalog, _) = SourcesCatalog::load_merged(custom)
        .await
        .map_err(|e| e.to_string())?;

    let downloader = PackageDownloader::new(None).map_err(|e| e.to_string())?;
    downloader
        .sync_component_by_id(&catalog, &component_id, force_redownload)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_preset(
    preset_id: String,
    force_redownload: bool,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<DownloadOutcome>, String> {
    let custom = state.custom_sources_path.lock().await.clone();
    let (catalog, _) = SourcesCatalog::load_merged(custom)
        .await
        .map_err(|e| e.to_string())?;

    let downloader = PackageDownloader::new(None).map_err(|e| e.to_string())?;
    downloader
        .sync_preset(&catalog, &preset_id, force_redownload)
        .await
        .map_err(|e| e.to_string())
}
