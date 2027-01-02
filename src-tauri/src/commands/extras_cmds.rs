use crate::commands::game_cmds::QuickIniConfig;
use crate::commands::log::emit_log;
use crate::core::paths::{sanitize_path_segment, AppPaths};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

// ============================================================================
// 1. Presets guardables de OptiScaler.ini
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IniPreset {
    pub id: String,
    pub name: String,
    pub config: QuickIniConfig,
}

fn atomic_write_json_sync(file: &Path, json: &str) -> Result<(), String> {
    use std::io::Write;

    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let file_name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "data.json".to_string());
    let tmp_path = file.with_file_name(format!(".{file_name}.{}.{}.tmp", std::process::id(), nanos));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp_path)?;
        f.write_all(json.as_bytes())?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.to_string());
    }

    if let Err(err) = std::fs::rename(&tmp_path, file) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.to_string());
    }

    Ok(())
}

fn try_load_ini_presets_from(file: &Path) -> Result<Vec<IniPreset>, String> {
    if !file.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(file)
        .map_err(|e| format!("No se pudo leer '{}': {e}", file.display()))?;
    serde_json::from_str::<Vec<IniPreset>>(&raw)
        .map_err(|e| format!("Archivo de presets INI corrupto '{}': {e}", file.display()))
}

fn load_ini_presets_from(file: &Path) -> Vec<IniPreset> {
    try_load_ini_presets_from(file).unwrap_or_default()
}

fn save_ini_presets_to(file: &Path, presets: &[IniPreset]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(presets).map_err(|e| e.to_string())?;
    atomic_write_json_sync(file, &json)
}

fn make_unique_id(prefix: &str, name: &str) -> String {
    let slug: String = name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { prefix } else { slug };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{slug}-{:x}", nanos & 0xFFFF_FFFF)
}

pub fn save_ini_preset_in(
    file: &Path,
    name: &str,
    config: QuickIniConfig,
    id: Option<String>,
) -> Result<Vec<IniPreset>, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("El nombre del preset no puede estar vacío.".to_string());
    }
    let mut presets = try_load_ini_presets_from(file)?;
    if let Some(existing_id) = id.filter(|s| !s.trim().is_empty()) {
        if let Some(found) = presets.iter_mut().find(|p| p.id == existing_id) {
            found.name = trimmed.to_string();
            found.config = config;
            save_ini_presets_to(file, &presets)?;
            return Ok(presets);
        }
    }
    if presets
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case(trimmed))
    {
        return Err(format!("Ya existe un preset llamado '{trimmed}'."));
    }
    presets.push(IniPreset {
        id: make_unique_id("ini", trimmed),
        name: trimmed.to_string(),
        config,
    });
    save_ini_presets_to(file, &presets)?;
    Ok(presets)
}

pub fn rename_ini_preset_in(
    file: &Path,
    id: &str,
    new_name: &str,
) -> Result<Vec<IniPreset>, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("El nuevo nombre del preset no puede estar vacío.".to_string());
    }
    let mut presets = try_load_ini_presets_from(file)?;
    if presets
        .iter()
        .any(|p| p.id != id && p.name.eq_ignore_ascii_case(trimmed))
    {
        return Err(format!("Ya existe otro preset llamado '{trimmed}'."));
    }
    let Some(target) = presets.iter_mut().find(|p| p.id == id) else {
        return Err("Preset no encontrado.".to_string());
    };
    target.name = trimmed.to_string();
    save_ini_presets_to(file, &presets)?;
    Ok(presets)
}

pub fn delete_ini_preset_in(file: &Path, id: &str) -> Result<Vec<IniPreset>, String> {
    let mut presets = try_load_ini_presets_from(file)?;
    let before = presets.len();
    presets.retain(|p| p.id != id);
    if presets.len() == before {
        return Err("Preset no encontrado.".to_string());
    }
    save_ini_presets_to(file, &presets)?;
    Ok(presets)
}

#[tauri::command]
pub fn list_ini_presets() -> Result<Vec<IniPreset>, String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    Ok(load_ini_presets_from(&paths.ini_presets_file))
}

#[tauri::command]
pub fn save_ini_preset(
    app: AppHandle,
    name: String,
    config: QuickIniConfig,
    id: Option<String>,
) -> Result<Vec<IniPreset>, String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let list = save_ini_preset_in(&paths.ini_presets_file, &name, config, id)?;
    emit_log(&app, "success", format!("Preset INI guardado: {}", name.trim()));
    Ok(list)
}

#[tauri::command]
pub fn rename_ini_preset(
    app: AppHandle,
    id: String,
    new_name: String,
) -> Result<Vec<IniPreset>, String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let list = rename_ini_preset_in(&paths.ini_presets_file, &id, &new_name)?;
    emit_log(
        &app,
        "info",
        format!("Preset INI renombrado a '{}'", new_name.trim()),
    );
    Ok(list)
}

#[tauri::command]
pub fn delete_ini_preset(app: AppHandle, id: String) -> Result<Vec<IniPreset>, String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let list = delete_ini_preset_in(&paths.ini_presets_file, &id)?;
    emit_log(&app, "info", "Preset INI eliminado.");
    Ok(list)
}

// ============================================================================
// 2. Bóveda local de versiones de DLLs de upscalers y selector por juego
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredDllVersion {
    pub id: String,
    /// "fsr" | "dlss" | "xess"
    pub kind: String,
    /// Nombre canónico: "amd_fidelityfx_upscaler_dx12.dll" | "nvngx_dlss.dll" | "libxess.dll"
    pub dll_name: String,
    /// Etiqueta elegida por el usuario (ej. "FSR 3.1.3", "DLSS 3.7.20", "XeSS 2.0")
    pub label: String,
    pub file_path: PathBuf,
    pub size_bytes: u64,
    pub sha256: String,
    pub added_at_unix_secs: u64,
}

/// Devuelve `(nombre_canónico_dll, ruta_relativa_en_juego)` para cada tipo de upscaler soportado.
pub fn upscaler_dll_spec(kind: &str) -> Option<(&'static str, PathBuf)> {
    match kind.trim().to_ascii_lowercase().as_str() {
        "fsr" => Some((
            "amd_fidelityfx_upscaler_dx12.dll",
            PathBuf::from("OptiScaler").join("amd_fidelityfx_upscaler_dx12.dll"),
        )),
        "dlss" => Some((
            "nvngx_dlss.dll",
            PathBuf::from("OptiScaler")
                .join("streamline")
                .join("nvngx_dlss.dll"),
        )),
        "xess" => Some((
            "libxess.dll",
            PathBuf::from("OptiScaler").join("libxess.dll"),
        )),
        _ => None,
    }
}

fn normalize_dir_key(target_dir: &Path) -> String {
    target_dir
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

fn is_strictly_inside_dir(candidate: &Path, root: &Path) -> bool {
    let Ok(canon_root) = std::fs::canonicalize(root) else {
        return false;
    };
    let Ok(canon_candidate) = std::fs::canonicalize(candidate) else {
        return false;
    };
    canon_candidate != canon_root && canon_candidate.starts_with(&canon_root)
}

fn try_load_dll_vault_from(index_file: &Path) -> Result<Vec<StoredDllVersion>, String> {
    if !index_file.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(index_file)
        .map_err(|e| format!("No se pudo leer '{}': {e}", index_file.display()))?;
    let parsed = serde_json::from_str::<Vec<StoredDllVersion>>(&raw)
        .map_err(|e| format!("Índice de bóveda DLL corrupto '{}': {e}", index_file.display()))?;
    Ok(parsed
        .into_iter()
        .filter(|v| v.file_path.is_file())
        .collect())
}

fn load_dll_vault_from(index_file: &Path) -> Vec<StoredDllVersion> {
    try_load_dll_vault_from(index_file).unwrap_or_default()
}

fn save_dll_vault_to(index_file: &Path, items: &[StoredDllVersion]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    atomic_write_json_sync(index_file, &json)
}

type AllGameOverrides = HashMap<String, HashMap<String, String>>;

fn try_load_game_overrides_from(file: &Path) -> Result<AllGameOverrides, String> {
    if !file.exists() {
        return Ok(HashMap::new());
    }
    let raw = std::fs::read_to_string(file)
        .map_err(|e| format!("No se pudo leer '{}': {e}", file.display()))?;
    serde_json::from_str::<AllGameOverrides>(&raw)
        .map_err(|e| format!("Archivo de overrides DLL corrupto '{}': {e}", file.display()))
}

fn load_game_overrides_from(file: &Path) -> AllGameOverrides {
    try_load_game_overrides_from(file).unwrap_or_default()
}

fn save_game_overrides_to(file: &Path, map: &AllGameOverrides) -> Result<(), String> {
    let json = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
    atomic_write_json_sync(file, &json)
}

fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// Resuelve las rutas de DLLs sobreescritas para un juego concreto (`ruta_relativa -> ruta_en_bóveda`),
/// usado por `install_to_game` para inyectar automáticamente las versiones elegidas sin tocar la caché global.
pub fn resolve_game_dll_overrides(paths: &AppPaths, target_dir: &Path) -> HashMap<PathBuf, PathBuf> {
    let all = load_game_overrides_from(&paths.game_dll_overrides_file);
    let key = normalize_dir_key(target_dir);
    let Some(per_game) = all.get(&key) else {
        return HashMap::new();
    };
    let vault = load_dll_vault_from(&paths.dll_vault_index_file);
    let mut resolved = HashMap::new();
    for (kind, ver_id) in per_game {
        let Some((_, rel_target)) = upscaler_dll_spec(kind) else {
            continue;
        };
        if let Some(entry) = vault
            .iter()
            .find(|v| v.id == *ver_id && v.kind.eq_ignore_ascii_case(kind) && v.file_path.is_file())
        {
            resolved.insert(rel_target, entry.file_path.clone());
        }
    }
    resolved
}

pub fn import_dll_version_in(
    vault_dir: &Path,
    index_file: &Path,
    kind: &str,
    label: &str,
    dll_path: &Path,
) -> Result<StoredDllVersion, String> {
    let Some((canonical_name, _)) = upscaler_dll_spec(kind) else {
        return Err(format!("Tipo de DLL no soportado: '{kind}'."));
    };
    if !dll_path.is_file() {
        return Err(format!("No se encontró el archivo '{}'.", dll_path.display()));
    }
    let ext = dll_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "dll" {
        return Err("Selecciona un archivo .dll válido.".to_string());
    }

    let trimmed_label = label.trim();
    let final_label = if trimmed_label.is_empty() {
        dll_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| canonical_name.to_string())
    } else {
        trimmed_label.to_string()
    };

    let norm_kind = kind.trim().to_ascii_lowercase();
    let id = make_unique_id(&norm_kind, &final_label);
    let dest_dir = vault_dir
        .join(sanitize_path_segment(&norm_kind))
        .join(sanitize_path_segment(&id));
    std::fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let dest_file = dest_dir.join(canonical_name);
    let size_bytes = std::fs::copy(dll_path, &dest_file).map_err(|e| e.to_string())?;
    let sha256 = sha256_file_hex(&dest_file)?;
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let entry = StoredDllVersion {
        id,
        kind: norm_kind,
        dll_name: canonical_name.to_string(),
        label: final_label,
        file_path: dest_file,
        size_bytes,
        sha256,
        added_at_unix_secs: now_secs,
    };

    let mut vault = try_load_dll_vault_from(index_file)?;
    vault.push(entry.clone());
    save_dll_vault_to(index_file, &vault)?;
    Ok(entry)
}

pub fn delete_dll_version_in(
    vault_root: &Path,
    index_file: &Path,
    overrides_file: &Path,
    version_id: &str,
) -> Result<(), String> {
    let mut vault = try_load_dll_vault_from(index_file)?;
    let Some(pos) = vault.iter().position(|v| v.id == version_id) else {
        return Err("Versión de DLL no encontrada.".to_string());
    };
    let removed = vault.remove(pos);
    if let Some(parent) = removed.file_path.parent() {
        if is_strictly_inside_dir(parent, vault_root) {
            let _ = std::fs::remove_dir_all(parent);
        }
    }
    save_dll_vault_to(index_file, &vault)?;

    // Limpiar referencias en overrides de juegos
    let mut overrides = try_load_game_overrides_from(overrides_file)?;
    let mut changed = false;
    for per_game in overrides.values_mut() {
        let before = per_game.len();
        per_game.retain(|_, v| v != version_id);
        if per_game.len() != before {
            changed = true;
        }
    }
    if changed {
        save_game_overrides_to(overrides_file, &overrides)?;
    }
    Ok(())
}

pub fn apply_game_dll_override_in(
    index_file: &Path,
    overrides_file: &Path,
    target_dir: &Path,
    kind: &str,
    version_id: Option<String>,
) -> Result<(HashMap<String, String>, bool), String> {
    let Some((canonical_name, rel_target)) = upscaler_dll_spec(kind) else {
        return Err(format!("Tipo de DLL no soportado: '{kind}'."));
    };
    let norm_kind = kind.trim().to_ascii_lowercase();
    let game_key = normalize_dir_key(target_dir);
    let mut all_overrides = try_load_game_overrides_from(overrides_file)?;
    let per_game = all_overrides.entry(game_key).or_default();

    let mut injected_immediately = false;
    let opti_dir = target_dir.join("OptiScaler");
    let backup_path = target_dir
        .join("_opti_backup")
        .join("dll_ab")
        .join(&rel_target);
    let mut absent_os = backup_path.as_os_str().to_os_string();
    absent_os.push(".absent");
    let absent_marker = PathBuf::from(absent_os);
    let dest_path = target_dir.join(&rel_target);

    if let Some(ver_id) = version_id.filter(|s| !s.trim().is_empty()) {
        let vault = try_load_dll_vault_from(index_file)?;
        let Some(entry) = vault
            .iter()
            .find(|v| v.id == ver_id && v.kind.eq_ignore_ascii_case(&norm_kind))
        else {
            return Err("La versión de DLL seleccionada no existe en la bóveda local.".to_string());
        };
        if !entry.file_path.is_file() {
            return Err(format!(
                "El archivo de la bóveda para '{}' ya no existe en disco.",
                entry.label
            ));
        }

        per_game.insert(norm_kind, entry.id.clone());

        // Si OptiScaler ya está instalado en el juego, inyectamos la DLL inmediatamente para pruebas A/B
        if opti_dir.is_dir() {
            if !backup_path.exists() && !absent_marker.exists() {
                if let Some(bp) = backup_path.parent() {
                    std::fs::create_dir_all(bp).map_err(|e| e.to_string())?;
                }
                if dest_path.is_file() {
                    std::fs::copy(&dest_path, &backup_path).map_err(|e| {
                        format!("No se pudo respaldar {canonical_name} antes de sobrescribir: {e}")
                    })?;
                } else {
                    std::fs::write(&absent_marker, b"").map_err(|e| {
                        format!("No se pudo marcar estado previo de {canonical_name}: {e}")
                    })?;
                }
            }
            if let Some(dp) = dest_path.parent() {
                std::fs::create_dir_all(dp).map_err(|e| e.to_string())?;
            }
            std::fs::copy(&entry.file_path, &dest_path).map_err(|e| {
                format!("No se pudo copiar {canonical_name} al juego: {e}")
            })?;
            injected_immediately = true;
        }
    } else {
        per_game.remove(&norm_kind);
        // Si existe backup previo del caché global, restaurarlo limpiamente;
        // si no existía DLL previa (marcado con `.absent`), eliminar la DLL inyectada.
        if opti_dir.is_dir() {
            if backup_path.is_file() {
                if let Some(dp) = dest_path.parent() {
                    std::fs::create_dir_all(dp).map_err(|e| e.to_string())?;
                }
                std::fs::copy(&backup_path, &dest_path).map_err(|e| e.to_string())?;
                let _ = std::fs::remove_file(&backup_path);
                injected_immediately = true;
            } else if absent_marker.is_file() {
                if dest_path.is_file() {
                    std::fs::remove_file(&dest_path).map_err(|e| {
                        format!("No se pudo eliminar la DLL inyectada {canonical_name}: {e}")
                    })?;
                }
                let _ = std::fs::remove_file(&absent_marker);
                injected_immediately = true;
            }
        }
    }

    let result_map = per_game.clone();
    save_game_overrides_to(overrides_file, &all_overrides)?;
    Ok((result_map, injected_immediately))
}

#[tauri::command]
pub fn list_dll_versions() -> Result<Vec<StoredDllVersion>, String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    Ok(load_dll_vault_from(&paths.dll_vault_index_file))
}

#[tauri::command]
pub fn import_dll_version(
    app: AppHandle,
    kind: String,
    label: String,
    dll_path: PathBuf,
) -> Result<StoredDllVersion, String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let entry = import_dll_version_in(
        &paths.dll_vault_dir,
        &paths.dll_vault_index_file,
        &kind,
        &label,
        &dll_path,
    )?;
    emit_log(
        &app,
        "success",
        format!(
            "DLL almacenada en bóveda local: {} ({}, {:.1} MB)",
            entry.label,
            entry.dll_name,
            entry.size_bytes as f64 / (1024.0 * 1024.0)
        ),
    );
    Ok(entry)
}

#[tauri::command]
pub fn delete_dll_version(app: AppHandle, version_id: String) -> Result<(), String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    delete_dll_version_in(
        &paths.dll_vault_dir,
        &paths.dll_vault_index_file,
        &paths.game_dll_overrides_file,
        &version_id,
    )?;
    emit_log(&app, "info", "Versión de DLL eliminada de la bóveda local.");
    Ok(())
}

#[tauri::command]
pub fn get_game_dll_overrides(target_dir: PathBuf) -> Result<HashMap<String, String>, String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let all = load_game_overrides_from(&paths.game_dll_overrides_file);
    let key = normalize_dir_key(&target_dir);
    Ok(all.get(&key).cloned().unwrap_or_default())
}

#[tauri::command]
pub fn apply_game_dll_override(
    app: AppHandle,
    target_dir: PathBuf,
    kind: String,
    version_id: Option<String>,
) -> Result<HashMap<String, String>, String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let (map, injected) = apply_game_dll_override_in(
        &paths.dll_vault_index_file,
        &paths.game_dll_overrides_file,
        &target_dir,
        &kind,
        version_id.clone(),
    )?;
    if let Some((canonical_name, _)) = upscaler_dll_spec(&kind) {
        if version_id.is_some() {
            emit_log(
                &app,
                "success",
                if injected {
                    format!("DLL A/B inyectada en juego: {canonical_name}")
                } else {
                    format!("DLL A/B seleccionada para próxima instalación: {canonical_name}")
                },
            );
        } else {
            emit_log(
                &app,
                "info",
                format!("DLL restaurada al valor por defecto de caché global: {canonical_name}"),
            );
        }
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let d = std::env::temp_dir().join(format!("optideck_extras_test_{name}_{nanos}"));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample_ini() -> QuickIniConfig {
        QuickIniConfig {
            overlay_menu: true,
            show_fps: true,
            dxgi_spoof: true,
            override_sharpness: true,
            sharpness: 0.35,
            hdr_enabled: false,
            shortcut_key: "0x2D".to_string(),
            fps_cap: 120,
            ..Default::default()
        }
    }

    #[test]
    fn ini_presets_crud_works_cleanly() {
        let dir = temp_dir("ini_presets");
        let file = dir.join("ini_presets.json");

        let list = save_ini_preset_in(&file, "Mi Perfil", sample_ini(), None).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Mi Perfil");
        let id = list[0].id.clone();

        // Duplicate name rejected
        assert!(save_ini_preset_in(&file, "mi perfil", sample_ini(), None).is_err());

        // Rename works
        let renamed = rename_ini_preset_in(&file, &id, "Perfil Comp").unwrap();
        assert_eq!(renamed[0].name, "Perfil Comp");

        // Delete works
        let after_del = delete_ini_preset_in(&file, &id).unwrap();
        assert!(after_del.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dll_vault_import_and_game_ab_swap_works() {
        let dir = temp_dir("dll_vault");
        let vault_dir = dir.join("dll_vault");
        let index_file = dir.join("dll_vault.json");
        let overrides_file = dir.join("game_dll_overrides.json");

        let src_v1 = dir.join("dlss_37.dll");
        let src_v2 = dir.join("dlss_38.dll");
        std::fs::write(&src_v1, b"DLSS_3_7_BYTES").unwrap();
        std::fs::write(&src_v2, b"DLSS_3_8_BYTES").unwrap();

        let v1 = import_dll_version_in(&vault_dir, &index_file, "dlss", "DLSS 3.7", &src_v1)
            .unwrap();
        let v2 = import_dll_version_in(&vault_dir, &index_file, "dlss", "DLSS 3.8", &src_v2)
            .unwrap();
        assert_eq!(v1.dll_name, "nvngx_dlss.dll");
        assert_eq!(load_dll_vault_from(&index_file).len(), 2);

        // Simulate an already-installed game with a global-cache nvngx_dlss.dll
        let game_dir = dir.join("MyGame");
        let streamline = game_dir.join("OptiScaler").join("streamline");
        std::fs::create_dir_all(&streamline).unwrap();
        std::fs::write(streamline.join("nvngx_dlss.dll"), b"GLOBAL_CACHE_DLSS").unwrap();

        // Apply v1 -> immediately injects into game and backs up global cache DLL
        let (ov1, injected1) = apply_game_dll_override_in(
            &index_file,
            &overrides_file,
            &game_dir,
            "dlss",
            Some(v1.id.clone()),
        )
        .unwrap();
        assert!(injected1);
        assert_eq!(ov1.get("dlss").map(String::as_str), Some(v1.id.as_str()));
        assert_eq!(
            std::fs::read(streamline.join("nvngx_dlss.dll")).unwrap(),
            b"DLSS_3_7_BYTES"
        );

        // Swap to v2 -> overwrites game DLL without touching backup or global cache
        let (_, injected2) = apply_game_dll_override_in(
            &index_file,
            &overrides_file,
            &game_dir,
            "dlss",
            Some(v2.id.clone()),
        )
        .unwrap();
        assert!(injected2);
        assert_eq!(
            std::fs::read(streamline.join("nvngx_dlss.dll")).unwrap(),
            b"DLSS_3_8_BYTES"
        );

        // Clear override -> restores original global cache DLL from backup
        let (ov_clear, restored) =
            apply_game_dll_override_in(&index_file, &overrides_file, &game_dir, "dlss", None)
                .unwrap();
        assert!(restored);
        assert!(!ov_clear.contains_key("dlss"));
        assert_eq!(
            std::fs::read(streamline.join("nvngx_dlss.dll")).unwrap(),
            b"GLOBAL_CACHE_DLSS"
        );

        // Delete v1 from vault
        delete_dll_version_in(&vault_dir, &index_file, &overrides_file, &v1.id).unwrap();
        assert_eq!(load_dll_vault_from(&index_file).len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
