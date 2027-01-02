use crate::core::scanner::{
    find_file_in_dir_case_insensitive, BACKUP_DIR_NAME, MANIFEST_FILENAME,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;
use walkdir::WalkDir;

const MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Carpetas propias de OptiScaler / mods que pueden recibir archivos en tiempo de ejecución
/// (`.log`, `.ini`, cachés) o ser creadas por el mod al abrir el juego (como `MFG-Unlocker/`).
/// Solo se marcan para borrado recursivo si NO existían antes de instalar.
const KNOWN_RUNTIME_MOD_DIRS: &[&str] = &["OptiScaler", "MFG-Unlocker"];

#[derive(Debug, Error)]
pub enum InstallerError {
    #[error("La carpeta destino del juego no existe o no es un directorio: '{0}'")]
    InvalidTargetDir(PathBuf),

    #[error(
        "Ya existe una instalación de OptiDeck en '{manifest_path}' (versión: '{installed_version}'). Desinstala o actualiza la instalación actual antes de instalar encima."
    )]
    AlreadyInstalled {
        manifest_path: PathBuf,
        installed_version: String,
    },

    #[error("No se encontró '{MANIFEST_FILENAME}' en '{0}'; no hay ninguna instalación registrada para desinstalar")]
    ManifestNotFound(PathBuf),

    #[error("Ruta relativa insegura o inválida en el paquete: '{0}'")]
    UnsafeRelativePath(PathBuf),

    #[error("El archivo origen no existe: '{0}'")]
    MissingSourceFile(PathBuf),

    #[error("Formato de archivo comprimido no soportado: '{0}'")]
    UnsupportedArchiveFormat(PathBuf),

    #[error("Error descomprimiendo archivo '{path}': {reason}")]
    ArchiveExtract { path: PathBuf, reason: String },

    #[error("Error de E/S en '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Error leyendo o escribiendo manifiesto '{path}': {source}")]
    ManifestJson {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("Error durante la instalación ({cause}). Se ejecutó rollback automático para restaurar la carpeta del juego.{rollback_note}")]
    RolledBack {
        cause: String,
        rollback_note: String,
    },
}

/// Origen de cada archivo a instalar dentro de la carpeta del juego.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BundleFilePayload {
    /// Copia desde un archivo local en disco (ej. DLL extraída de la caché).
    FilePath { source_path: PathBuf },
    /// Escribe contenido generado en memoria (ej. `OptiScaler.ini` generado por `profiles.rs`).
    InlineContent { content: String },
}

/// Especificación de un archivo individual incluido en el bundle a instalar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleFileSpec {
    /// Ruta relativa destino dentro de la carpeta del ejecutable (ej. `dxgi.dll`, `OptiScaler.ini`, `plugins/OptiPatcher.asi`).
    pub relative_target_path: PathBuf,
    pub payload: BundleFilePayload,
    #[serde(default)]
    pub component_id: Option<String>,
    #[serde(default)]
    pub component_version: Option<String>,
}

/// Referencia resumida de un componente incluido en el bundle instalado.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledComponentInfo {
    pub component_id: String,
    pub repo: String,
    pub version_tag: String,
}

/// Solicitud completa para `install_bundle`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallBundleRequest {
    /// Directorio destino donde reside el `.exe` principal del juego.
    pub target_dir: PathBuf,
    /// Versión global del bundle o preset instalado (ej. `"Full Stack @ 2026-12-24"` o tag principal).
    pub bundle_version: String,
    /// Nombre del preset utilizado (ej. `"Full Stack"`).
    pub preset_name: String,
    /// Proxy DLL empleado (ej. `"dxgi.dll"`, `"winmm.dll"`).
    pub proxy_dll: String,
    /// Identificador del perfil aplicado a `OptiScaler.ini` (opcional).
    #[serde(default)]
    pub profile_name: Option<String>,
    /// Lista de componentes y tags instalados.
    #[serde(default)]
    pub components: Vec<InstalledComponentInfo>,
    /// Archivos a desplegar en `target_dir`.
    pub files: Vec<BundleFileSpec>,
}

/// Entrada individual registrada en `_opti_manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestFileEntry {
    pub relative_path: PathBuf,
    pub sha256: String,
    pub size_bytes: u64,
    pub replaced_original: bool,
    /// Ruta relativa exacta (con casing original en ext4/btrfs) del archivo original reemplazado.
    pub original_relative_path: Option<PathBuf>,
    /// Ruta relativa dentro de `_opti_backup/` donde se resguardó el archivo original.
    pub backup_relative_path: Option<PathBuf>,
    pub component_id: Option<String>,
    pub component_version: Option<String>,
}

/// Contenido persistido en `_opti_manifest.json` dentro de la carpeta del juego.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallManifest {
    pub schema_version: u32,
    pub bundle_version: String,
    pub preset_name: String,
    pub proxy_dll: String,
    pub profile_name: Option<String>,
    pub installed_at_unix_secs: u64,
    pub components: Vec<InstalledComponentInfo>,
    pub files: Vec<ManifestFileEntry>,
    /// Directorios relativos creados por OptiManager durante la instalación (para eliminarlos al desinstalar).
    #[serde(default)]
    pub created_dirs: Vec<PathBuf>,
    /// Carpetas propias de OptiScaler/mods (ej. `OptiScaler`, `MFG-Unlocker`) que NO existían
    /// antes de instalar y deben borrarse recursivamente al desinstalar aunque contengan logs/cachés runtime.
    #[serde(default)]
    pub runtime_cleanup_dirs: Vec<PathBuf>,
}

/// Resultado de `install_bundle`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallResult {
    pub target_dir: PathBuf,
    pub manifest_path: PathBuf,
    pub backup_dir: PathBuf,
    pub installed_files_count: usize,
    pub backed_up_files_count: usize,
    pub manifest: InstallManifest,
}

/// Resultado de `uninstall_bundle`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UninstallResult {
    pub target_dir: PathBuf,
    pub removed_files: Vec<PathBuf>,
    pub restored_files: Vec<PathBuf>,
    pub missing_files: Vec<PathBuf>,
}

/// Registro transaccional en memoria para ejecutar rollback automático si ocurre cualquier fallo.
struct BackupRecord {
    original_path: PathBuf,
    backup_path: PathBuf,
}

#[derive(Default)]
struct TransactionLog {
    copied_files: Vec<PathBuf>,
    backed_up_files: Vec<BackupRecord>,
    created_dirs: Vec<PathBuf>,
    manifest_path: Option<PathBuf>,
    backup_root: Option<PathBuf>,
}

impl TransactionLog {
    fn rollback(&self) -> Vec<String> {
        let mut warnings = Vec::new();

        // 1. Eliminar manifiesto si se llegó a crear (o su temporal)
        if let Some(m_path) = &self.manifest_path {
            let tmp = m_path.with_extension("json.tmp");
            if tmp.exists() {
                let _ = std::fs::remove_file(&tmp);
            }
            if m_path.exists() {
                if let Err(e) = std::fs::remove_file(m_path) {
                    warnings.push(format!("No se pudo eliminar '{}': {e}", m_path.display()));
                }
            }
        }

        // 2. Eliminar todos los archivos recién copiados en orden inverso
        for copied in self.copied_files.iter().rev() {
            if copied.exists() {
                if let Err(e) = std::fs::remove_file(copied) {
                    warnings.push(format!(
                        "No se pudo borrar archivo copiado '{}': {e}",
                        copied.display()
                    ));
                }
            }
        }

        // 3. Restaurar todos los archivos originales desde `_opti_backup/` en orden inverso
        for rec in self.backed_up_files.iter().rev() {
            if rec.backup_path.exists() {
                if let Some(parent) = rec.original_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(e) = move_file_cross_fs(&rec.backup_path, &rec.original_path) {
                    warnings.push(format!(
                        "No se pudo restaurar '{}' desde '{}': {e}",
                        rec.original_path.display(),
                        rec.backup_path.display()
                    ));
                }
            }
        }

        // 4. Limpiar directorios vacíos creados durante la instalación
        for dir in self.created_dirs.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }

        // 5. Eliminar `_opti_backup/` si quedó vacío
        if let Some(backup_root) = &self.backup_root {
            remove_empty_dirs_bottom_up(backup_root);
        }

        warnings
    }
}

/// Instala un bundle de archivos en la carpeta del juego con garantías transaccionales:
/// 1. Bloquea si ya existe `_opti_manifest.json` (sugiriendo desinstalar/actualizar primero).
/// 2. Mueve cualquier archivo existente a `_opti_backup/` conservando su ruta relativa.
/// 3. Calcula SHA-256 de cada archivo instalado y escribe `_opti_manifest.json`.
/// 4. Ante cualquier error intermedio, realiza rollback automático completo.
pub fn install_bundle(request: &InstallBundleRequest) -> Result<InstallResult, InstallerError> {
    install_bundle_with_progress(request, &|_| {})
}

/// Igual que `install_bundle`, pero notifica cada paso (copia, backup, rollback) mediante `progress`.
pub fn install_bundle_with_progress(
    request: &InstallBundleRequest,
    progress: &dyn Fn(&str),
) -> Result<InstallResult, InstallerError> {
    let target_dir = &request.target_dir;
    if !target_dir.exists() || !target_dir.is_dir() {
        return Err(InstallerError::InvalidTargetDir(target_dir.clone()));
    }

    // 1. Verificar de forma case-insensitive si ya existe `_opti_manifest.json`
    if let Some(existing_manifest) =
        find_file_in_dir_case_insensitive(target_dir, MANIFEST_FILENAME).map_err(|source| {
            InstallerError::Io {
                path: target_dir.clone(),
                source,
            }
        })?
    {
        let installed_version = read_manifest_version_best_effort(&existing_manifest);
        return Err(InstallerError::AlreadyInstalled {
            manifest_path: existing_manifest,
            installed_version,
        });
    }

    let mut tx = TransactionLog {
        backup_root: Some(target_dir.join(BACKUP_DIR_NAME)),
        ..Default::default()
    };

    match execute_install(request, &mut tx, progress) {
        Ok(result) => Ok(result),
        Err(err) => {
            progress(&format!("Error: {err}. Ejecutando rollback automático..."));
            let rollback_warnings = tx.rollback();
            progress("Rollback completado: carpeta del juego restaurada.");
            let rollback_note = if rollback_warnings.is_empty() {
                String::new()
            } else {
                format!(" Advertencias durante rollback: {}", rollback_warnings.join("; "))
            };
            Err(InstallerError::RolledBack {
                cause: err.to_string(),
                rollback_note,
            })
        }
    }
}

fn execute_install(
    request: &InstallBundleRequest,
    tx: &mut TransactionLog,
    progress: &dyn Fn(&str),
) -> Result<InstallResult, InstallerError> {
    let target_dir = &request.target_dir;
    let backup_dir = target_dir.join(BACKUP_DIR_NAME);
    let manifest_path = target_dir.join(MANIFEST_FILENAME);
    tx.manifest_path = Some(manifest_path.clone());

    // Registrar qué carpetas conocidas de OptiScaler/mods NO existían antes de la instalación
    // (así nunca tocaremos ninguna carpeta preexistente del juego).
    let mut runtime_cleanup_dirs: Vec<PathBuf> = Vec::new();
    for &mod_dir in KNOWN_RUNTIME_MOD_DIRS {
        let already_exists = find_file_in_dir_case_insensitive(target_dir, mod_dir)
            .map_err(|source| InstallerError::Io {
                path: target_dir.clone(),
                source,
            })?
            .is_some();
        if !already_exists {
            runtime_cleanup_dirs.push(PathBuf::from(mod_dir));
        }
    }

    let mut manifest_entries = Vec::with_capacity(request.files.len());
    let mut backed_up_count: usize = 0;

    for spec in &request.files {
        let rel_path = validate_safe_relative_path(&spec.relative_target_path)?;
        let dest_path = target_dir.join(&rel_path);

        // Crear subdirectorios padres necesarios en `target_dir` registrando los recién creados
        if let Some(dest_parent) = dest_path.parent() {
            ensure_dirs_tracked(target_dir, dest_parent, &mut tx.created_dirs)?;
        }

        // Comprobar de forma case-insensitive si ya existe un archivo en esa carpeta con ese nombre
        let mut replaced_original = false;
        let mut original_relative_path = None;
        let mut backup_relative_path = None;

        if let (Some(dest_parent), Some(file_name)) =
            (dest_path.parent(), dest_path.file_name().and_then(|n| n.to_str()))
        {
            if let Some(existing_file) =
                find_file_in_dir_case_insensitive(dest_parent, file_name).map_err(|source| {
                    InstallerError::Io {
                        path: dest_parent.to_path_buf(),
                        source,
                    }
                })?
            {
                if existing_file.is_file() {
                    let orig_rel = existing_file
                        .strip_prefix(target_dir)
                        .unwrap_or(&rel_path)
                        .to_path_buf();
                    let backup_dest = backup_dir.join(&orig_rel);

                    if let Some(backup_parent) = backup_dest.parent() {
                        std::fs::create_dir_all(backup_parent).map_err(|source| {
                            InstallerError::Io {
                                path: backup_parent.to_path_buf(),
                                source,
                            }
                        })?;
                    }

                    progress(&format!(
                        "Respaldando original: {}",
                        orig_rel.display()
                    ));
                    move_file_cross_fs(&existing_file, &backup_dest)?;
                    tx.backed_up_files.push(BackupRecord {
                        original_path: existing_file,
                        backup_path: backup_dest,
                    });

                    replaced_original = true;
                    original_relative_path = Some(orig_rel.clone());
                    backup_relative_path = Some(orig_rel);
                    backed_up_count += 1;
                }
            }
        }

        // Copiar o escribir el nuevo archivo y calcular SHA-256 al vuelo
        progress(&format!("Copiando {}", rel_path.display()));
        let (size_bytes, sha256) = match &spec.payload {
            BundleFilePayload::FilePath { source_path } => {
                if !source_path.exists() || !source_path.is_file() {
                    return Err(InstallerError::MissingSourceFile(source_path.clone()));
                }
                copy_file_and_hash(source_path, &dest_path)?
            }
            BundleFilePayload::InlineContent { content } => {
                write_bytes_and_hash(content.as_bytes(), &dest_path)?
            }
        };

        tx.copied_files.push(dest_path);

        manifest_entries.push(ManifestFileEntry {
            relative_path: rel_path,
            sha256,
            size_bytes,
            replaced_original,
            original_relative_path,
            backup_relative_path,
            component_id: spec.component_id.clone(),
            component_version: spec.component_version.clone(),
        });
    }

    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let created_dirs_rel: Vec<PathBuf> = tx
        .created_dirs
        .iter()
        .filter_map(|abs| abs.strip_prefix(target_dir).ok().map(Path::to_path_buf))
        .collect();

    let manifest = InstallManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        bundle_version: request.bundle_version.clone(),
        preset_name: request.preset_name.clone(),
        proxy_dll: request.proxy_dll.clone(),
        profile_name: request.profile_name.clone(),
        installed_at_unix_secs: now_unix,
        components: request.components.clone(),
        files: manifest_entries,
        created_dirs: created_dirs_rel,
        runtime_cleanup_dirs,
    };

    progress("Escribiendo _opti_manifest.json");
    // Escritura atómica del `_opti_manifest.json`
    let serialized =
        serde_json::to_string_pretty(&manifest).map_err(|source| InstallerError::ManifestJson {
            path: manifest_path.clone(),
            source,
        })?;
    let tmp_manifest = manifest_path.with_extension("json.tmp");
    std::fs::write(&tmp_manifest, serialized.as_bytes()).map_err(|source| InstallerError::Io {
        path: tmp_manifest.clone(),
        source,
    })?;
    std::fs::rename(&tmp_manifest, &manifest_path).map_err(|source| InstallerError::Io {
        path: manifest_path.clone(),
        source,
    })?;

    Ok(InstallResult {
        target_dir: target_dir.clone(),
        manifest_path,
        backup_dir,
        installed_files_count: manifest.files.len(),
        backed_up_files_count: backed_up_count,
        manifest,
    })
}

/// Desinstala exactamente los archivos listados en `_opti_manifest.json`, restaura todos los originales
/// desde `_opti_backup/` y elimina `_opti_manifest.json` y `_opti_backup/`, dejando el juego intacto.
pub fn uninstall_bundle(target_dir: &Path) -> Result<UninstallResult, InstallerError> {
    uninstall_bundle_with_progress(target_dir, &|_| {})
}

/// Igual que `uninstall_bundle`, notificando cada archivo eliminado/restaurado.
pub fn uninstall_bundle_with_progress(
    target_dir: &Path,
    progress: &dyn Fn(&str),
) -> Result<UninstallResult, InstallerError> {
    if !target_dir.exists() || !target_dir.is_dir() {
        return Err(InstallerError::InvalidTargetDir(target_dir.to_path_buf()));
    }

    let manifest_path = find_file_in_dir_case_insensitive(target_dir, MANIFEST_FILENAME)
        .map_err(|source| InstallerError::Io {
            path: target_dir.to_path_buf(),
            source,
        })?
        .ok_or_else(|| InstallerError::ManifestNotFound(target_dir.to_path_buf()))?;

    let raw = std::fs::read_to_string(&manifest_path).map_err(|source| InstallerError::Io {
        path: manifest_path.clone(),
        source,
    })?;

    let manifest: InstallManifest =
        serde_json::from_str(&raw).map_err(|source| InstallerError::ManifestJson {
            path: manifest_path.clone(),
            source,
        })?;

    let backup_dir = target_dir.join(BACKUP_DIR_NAME);
    let mut removed_files = Vec::new();
    let mut restored_files = Vec::new();
    let mut missing_files = Vec::new();
    let mut uninstall_errors: Vec<String> = Vec::new();
    let mut remaining_entries: Vec<ManifestFileEntry> = Vec::new();

    for entry in &manifest.files {
        let rel_path = match validate_safe_relative_path(&entry.relative_path) {
            Ok(p) => p,
            Err(err) => {
                uninstall_errors.push(format!("{}: {err}", entry.relative_path.display()));
                remaining_entries.push(entry.clone());
                continue;
            }
        };
        let installed_file = target_dir.join(&rel_path);

        // 1. Borrar exactamente el archivo instalado listado en el manifiesto
        let mut entry_failed = false;
        if installed_file.exists() && installed_file.is_file() {
            match std::fs::remove_file(&installed_file) {
                Ok(()) => {
                    progress(&format!("Eliminado {}", rel_path.display()));
                    removed_files.push(installed_file.clone());
                }
                Err(source) => {
                    uninstall_errors.push(format!(
                        "No se pudo eliminar '{}': {source}",
                        installed_file.display()
                    ));
                    entry_failed = true;
                }
            }
        } else {
            missing_files.push(installed_file.clone());
        }

        // 2. Restaurar el archivo original desde `_opti_backup/` si fue reemplazado
        if !entry_failed && entry.replaced_original {
            if let Some(backup_rel) = &entry.backup_relative_path {
                match validate_safe_relative_path(backup_rel) {
                    Ok(safe_backup_rel) => {
                        let backup_source = backup_dir.join(&safe_backup_rel);

                        let restore_rel = entry
                            .original_relative_path
                            .as_ref()
                            .unwrap_or(&safe_backup_rel);
                        match validate_safe_relative_path(restore_rel) {
                            Ok(safe_restore_rel) => {
                                let restore_dest = target_dir.join(&safe_restore_rel);

                                if backup_source.exists() && backup_source.is_file() {
                                    let parent_ok = if let Some(parent) = restore_dest.parent() {
                                        std::fs::create_dir_all(parent).map_err(|source| {
                                            format!(
                                                "No se pudo crear '{}': {source}",
                                                parent.display()
                                            )
                                        })
                                    } else {
                                        Ok(())
                                    };

                                    match parent_ok.and_then(|()| {
                                        move_file_cross_fs(&backup_source, &restore_dest)
                                            .map_err(|e| e.to_string())
                                    }) {
                                        Ok(()) => {
                                            progress(&format!(
                                                "Restaurado {}",
                                                safe_restore_rel.display()
                                            ));
                                            restored_files.push(restore_dest);
                                        }
                                        Err(err_msg) => {
                                            uninstall_errors.push(err_msg);
                                            entry_failed = true;
                                        }
                                    }
                                }
                            }
                            Err(err) => {
                                uninstall_errors
                                    .push(format!("{}: {err}", restore_rel.display()));
                                entry_failed = true;
                            }
                        }
                    }
                    Err(err) => {
                        uninstall_errors.push(format!("{}: {err}", backup_rel.display()));
                        entry_failed = true;
                    }
                }
            }
        }

        if entry_failed {
            remaining_entries.push(entry.clone());
        } else {
            // 3. Limpiar subdirectorios vacíos intermedios que ya no tengan archivos
            cleanup_empty_ancestors(target_dir, installed_file.parent());
        }
    }

    // 3b. Borrado recursivo (`remove_dir_all`) de las carpetas propias creadas por la instalación
    //     y de las carpetas runtime de mods registradas explícitamente en `runtime_cleanup_dirs`.
    //     Nunca se toca ninguna carpeta que contenga un archivo original restaurado o un archivo
    //     pendiente (bloqueado). En manifiestos legacy sin `runtime_cleanup_dirs`, NO se borra
    //     ninguna carpeta con `remove_dir_all` para evitar pérdida de datos de usuario.
    let mut owned_dirs_to_remove: Vec<PathBuf> = Vec::new();
    for rel_dir in &manifest.created_dirs {
        if let Ok(safe_rel) = validate_safe_relative_path(rel_dir) {
            owned_dirs_to_remove.push(target_dir.join(safe_rel));
        }
    }

    for rel_dir in &manifest.runtime_cleanup_dirs {
        if let Ok(safe_rel) = validate_safe_relative_path(rel_dir) {
            if let Some(name) = safe_rel.file_name().and_then(|n| n.to_str()) {
                if let Ok(Some(actual)) = find_file_in_dir_case_insensitive(target_dir, name) {
                    if actual.is_dir() {
                        owned_dirs_to_remove.push(actual);
                    }
                }
            }
        }
    }

    let remaining_paths: Vec<PathBuf> = remaining_entries
        .iter()
        .filter_map(|e| validate_safe_relative_path(&e.relative_path).ok())
        .map(|rel| target_dir.join(rel))
        .collect();

    // Más profundos primero para limpiar limpiamente
    owned_dirs_to_remove.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    owned_dirs_to_remove.dedup();
    for dir in &owned_dirs_to_remove {
        if dir == target_dir || !dir.exists() || !dir.is_dir() {
            continue;
        }
        let protects_file = restored_files.iter().any(|rf| rf.starts_with(dir))
            || remaining_paths.iter().any(|rp| rp.starts_with(dir));
        if protects_file {
            remove_empty_dirs_bottom_up(dir);
        } else {
            let rel_display = dir.strip_prefix(target_dir).unwrap_or(dir);
            if std::fs::remove_dir_all(dir).is_ok() {
                progress(&format!("Eliminado {}/", rel_display.display()));
            }
        }
    }

    // 3c. Limpieza de directorios ancestros que hayan quedado vacíos
    let mut empty_ancestors: Vec<PathBuf> = Vec::new();
    for entry in &manifest.files {
        if let Ok(safe_rel) = validate_safe_relative_path(&entry.relative_path) {
            let mut cur = target_dir.join(safe_rel).parent().map(Path::to_path_buf);
            while let Some(d) = cur {
                if d == target_dir {
                    break;
                }
                empty_ancestors.push(d.clone());
                cur = d.parent().map(Path::to_path_buf);
            }
        }
    }
    empty_ancestors.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    empty_ancestors.dedup();
    for dir in &empty_ancestors {
        remove_empty_dirs_bottom_up(dir);
    }

    if !uninstall_errors.is_empty() {
        // Actualizar el manifiesto para conservar solo los archivos pendientes (bloqueados)
        // de modo que un reintento posterior pueda completar la desinstalación limpiamente.
        let mut partial_manifest = manifest;
        partial_manifest.files = remaining_entries;
        if let Ok(serialized) = serde_json::to_vec_pretty(&partial_manifest) {
            let _ = write_bytes_and_hash(&serialized, &manifest_path);
        }
        remove_empty_dirs_bottom_up(&backup_dir);
        return Err(InstallerError::Io {
            path: target_dir.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::Other,
                format!(
                    "Desinstalación incompleta (archivos bloqueados o con error): {}",
                    uninstall_errors.join("; ")
                ),
            ),
        });
    }

    // 4. Eliminar `_opti_manifest.json` y limpiar `_opti_backup/` vacío
    std::fs::remove_file(&manifest_path).map_err(|source| InstallerError::Io {
        path: manifest_path,
        source,
    })?;
    remove_empty_dirs_bottom_up(&backup_dir);

    Ok(UninstallResult {
        target_dir: target_dir.to_path_buf(),
        removed_files,
        restored_files,
        missing_files,
    })
}

/// Resultado de `export_portable_pack_files`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortableExportResult {
    pub pack_dir: PathBuf,
    pub files_exported: usize,
    pub total_bytes: u64,
    pub included_setup_bat: bool,
}

/// Script por defecto `setup_windows.bat` para el pack portable cuando no viene en el `.7z` de OptiScaler.
pub const DEFAULT_PORTABLE_SETUP_BAT: &str = "@echo off\r\n\
title OptiScaler Portable Setup (OptiDeck)\r\n\
echo ===================================================\r\n\
echo   OptiScaler Portable - Instalacion Manual Rapida\r\n\
echo ===================================================\r\n\
echo.\r\n\
echo Copia el contenido de esta carpeta junto al .exe del juego\r\n\
echo y elige el nombre del proxy DLL para renombrar OptiScaler.dll:\r\n\
echo   [1] dxgi.dll (recomendado)\r\n\
echo   [2] winmm.dll (si usas ReShade en dxgi.dll)\r\n\
echo   [3] version.dll\r\n\
echo   [4] dbghelp.dll\r\n\
set /p choice=Elige una opcion (1-4): \r\n\
set proxy=dxgi.dll\r\n\
if \"%choice%\"==\"2\" set proxy=winmm.dll\r\n\
if \"%choice%\"==\"3\" set proxy=version.dll\r\n\
if \"%choice%\"==\"4\" set proxy=dbghelp.dll\r\n\
if exist \"%~dp0OptiScaler.dll\" (\r\n\
  copy /Y \"%~dp0OptiScaler.dll\" \"%~dp0%proxy%\" >nul\r\n\
  echo Listo: creado %proxy% junto a OptiScaler.ini y carpeta OptiScaler\\.\r\n\
) else (\r\n\
  echo No se encontro OptiScaler.dll en esta carpeta.\r\n\
)\r\n\
pause\r\n";

/// Construye `<dest_parent>/OptiScaler Portable/` con la estructura limpia estilo OptiScaler Frankestein.
pub fn export_portable_pack_files(
    dest_parent: &Path,
    files: &[BundleFileSpec],
    include_setup_bat: bool,
    progress: &dyn Fn(&str),
) -> Result<PortableExportResult, InstallerError> {
    if !dest_parent.exists() || !dest_parent.is_dir() {
        return Err(InstallerError::InvalidTargetDir(dest_parent.to_path_buf()));
    }

    let pack_dir = dest_parent.join("OptiScaler Portable");
    if pack_dir.exists() {
        std::fs::remove_dir_all(&pack_dir).map_err(|source| InstallerError::Io {
            path: pack_dir.clone(),
            source,
        })?;
    }

    // Garantizar estructura base `OptiScaler/custom`, `OptiScaler/plugins`
    for sub in ["OptiScaler/custom", "OptiScaler/plugins"] {
        let dir = pack_dir.join(sub);
        std::fs::create_dir_all(&dir).map_err(|source| InstallerError::Io {
            path: dir,
            source,
        })?;
    }

    let mut exported = 0usize;
    let mut total_bytes = 0u64;
    let mut has_setup_bat = false;

    for spec in files {
        let rel = validate_safe_relative_path(&spec.relative_target_path)?;
        if rel
            .file_name()
            .map(|n| n.to_string_lossy().eq_ignore_ascii_case("setup_windows.bat"))
            .unwrap_or(false)
        {
            if !include_setup_bat {
                continue;
            }
            has_setup_bat = true;
        }

        let dest_path = pack_dir.join(&rel);
        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| InstallerError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }

        progress(&format!("Exportando {}", rel.display()));
        let (bytes, _) = match &spec.payload {
            BundleFilePayload::FilePath { source_path } => {
                if !source_path.exists() || !source_path.is_file() {
                    return Err(InstallerError::MissingSourceFile(source_path.clone()));
                }
                copy_file_and_hash(source_path, &dest_path)?
            }
            BundleFilePayload::InlineContent { content } => {
                write_bytes_and_hash(content.as_bytes(), &dest_path)?
            }
        };

        exported += 1;
        total_bytes += bytes;
    }

    if include_setup_bat && !has_setup_bat {
        let bat_path = pack_dir.join("setup_windows.bat");
        progress("Generando setup_windows.bat");
        let (bytes, _) = write_bytes_and_hash(DEFAULT_PORTABLE_SETUP_BAT.as_bytes(), &bat_path)?;
        exported += 1;
        total_bytes += bytes;
        has_setup_bat = true;
    }

    Ok(PortableExportResult {
        pack_dir,
        files_exported: exported,
        total_bytes,
        included_setup_bat: has_setup_bat,
    })
}

/// Lee `_opti_manifest.json` (si existe) de forma case-insensitive.
pub fn read_manifest(target_dir: &Path) -> Result<Option<InstallManifest>, InstallerError> {
    let Some(path) = find_file_in_dir_case_insensitive(target_dir, MANIFEST_FILENAME).map_err(
        |source| InstallerError::Io {
            path: target_dir.to_path_buf(),
            source,
        },
    )?
    else {
        return Ok(None);
    };
    let raw = std::fs::read_to_string(&path).map_err(|source| InstallerError::Io {
        path: path.clone(),
        source,
    })?;
    serde_json::from_str(&raw)
        .map(Some)
        .map_err(|source| InstallerError::ManifestJson { path, source })
}

/// Extrae un paquete `.zip` o `.7z` de la caché local a un directorio destino `PathBuf`,
/// devolviendo la lista de rutas `PathBuf` de los archivos extraídos.
pub fn extract_cached_archive(
    archive_path: &Path,
    dest_dir: &Path,
) -> Result<Vec<PathBuf>, InstallerError> {
    if !archive_path.exists() || !archive_path.is_file() {
        return Err(InstallerError::MissingSourceFile(archive_path.to_path_buf()));
    }

    std::fs::create_dir_all(dest_dir).map_err(|source| InstallerError::Io {
        path: dest_dir.to_path_buf(),
        source,
    })?;

    let ext = archive_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "zip" => extract_zip(archive_path, dest_dir)?,
        "7z" => {
            sevenz_rust::decompress_file(archive_path, dest_dir).map_err(|e| {
                InstallerError::ArchiveExtract {
                    path: archive_path.to_path_buf(),
                    reason: e.to_string(),
                }
            })?;
        }
        _ => {
            return Err(InstallerError::UnsupportedArchiveFormat(
                archive_path.to_path_buf(),
            ))
        }
    }

    let extracted_files = WalkDir::new(dest_dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();

    Ok(extracted_files)
}

fn extract_zip(archive_path: &Path, dest_dir: &Path) -> Result<(), InstallerError> {
    let file = std::fs::File::open(archive_path).map_err(|source| InstallerError::Io {
        path: archive_path.to_path_buf(),
        source,
    })?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| InstallerError::ArchiveExtract {
            path: archive_path.to_path_buf(),
            reason: e.to_string(),
        })?;

    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|e| InstallerError::ArchiveExtract {
                path: archive_path.to_path_buf(),
                reason: e.to_string(),
            })?;

        // `enclosed_name()` previene ataques Zip Slip (`../`)
        let enclosed = match entry.enclosed_name() {
            Some(p) => p.to_path_buf(),
            None => continue,
        };
        let out_path = dest_dir.join(enclosed);

        if entry.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|source| InstallerError::Io {
                path: out_path,
                source,
            })?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|source| InstallerError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
            let mut out_file =
                std::fs::File::create(&out_path).map_err(|source| InstallerError::Io {
                    path: out_path.clone(),
                    source,
                })?;
            std::io::copy(&mut entry, &mut out_file).map_err(|source| InstallerError::Io {
                path: out_path,
                source,
            })?;
        }
    }

    Ok(())
}

/// Valida que una ruta relativa no sea absoluta ni contenga `..` (path traversal).
fn validate_safe_relative_path(path: &Path) -> Result<PathBuf, InstallerError> {
    if path.as_os_str().is_empty() || path.is_absolute() {
        return Err(InstallerError::UnsafeRelativePath(path.to_path_buf()));
    }

    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(InstallerError::UnsafeRelativePath(path.to_path_buf()));
            }
        }
    }

    if clean.as_os_str().is_empty() {
        return Err(InstallerError::UnsafeRelativePath(path.to_path_buf()));
    }
    Ok(clean)
}

/// Crea subdirectorios entre `root` y `target_dir`, registrando cada carpeta nueva para rollback.
fn ensure_dirs_tracked(
    root: &Path,
    dir: &Path,
    created_dirs: &mut Vec<PathBuf>,
) -> Result<(), InstallerError> {
    if dir == root || dir.exists() {
        return Ok(());
    }
    if let Some(parent) = dir.parent() {
        ensure_dirs_tracked(root, parent, created_dirs)?;
    }
    std::fs::create_dir(dir).map_err(|source| InstallerError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    created_dirs.push(dir.to_path_buf());
    Ok(())
}

/// Mueve un archivo con `rename` y fallback automático `copy + remove_file` si cruza particiones.
fn move_file_cross_fs(src: &Path, dst: &Path) -> Result<(), InstallerError> {
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    std::fs::copy(src, dst).map_err(|source| InstallerError::Io {
        path: dst.to_path_buf(),
        source,
    })?;
    std::fs::remove_file(src).map_err(|source| InstallerError::Io {
        path: src.to_path_buf(),
        source,
    })?;
    Ok(())
}

fn unique_tmp_path(dst: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let file_name = dst
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    dst.with_file_name(format!(".{file_name}.{pid}.{nanos}.tmp"))
}

fn copy_file_and_hash(src: &Path, dst: &Path) -> Result<(u64, String), InstallerError> {
    let mut reader = std::fs::File::open(src).map_err(|source| InstallerError::Io {
        path: src.to_path_buf(),
        source,
    })?;
    let tmp_path = unique_tmp_path(dst);
    let mut writer = std::fs::File::create(&tmp_path).map_err(|source| InstallerError::Io {
        path: tmp_path.clone(),
        source,
    })?;

    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut total: u64 = 0;

    let copy_res = (|| -> Result<(), InstallerError> {
        loop {
            let n = reader.read(&mut buf).map_err(|source| InstallerError::Io {
                path: src.to_path_buf(),
                source,
            })?;
            if n == 0 {
                break;
            }
            writer
                .write_all(&buf[..n])
                .map_err(|source| InstallerError::Io {
                    path: tmp_path.clone(),
                    source,
                })?;
            hasher.update(&buf[..n]);
            total += n as u64;
        }

        writer.flush().map_err(|source| InstallerError::Io {
            path: tmp_path.clone(),
            source,
        })?;
        writer.sync_all().map_err(|source| InstallerError::Io {
            path: tmp_path.clone(),
            source,
        })?;
        Ok(())
    })();

    drop(writer);

    if let Err(err) = copy_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(source) = std::fs::rename(&tmp_path, dst) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(InstallerError::Io {
            path: dst.to_path_buf(),
            source,
        });
    }

    Ok((total, digest_to_hex(&hasher.finalize())))
}

fn write_bytes_and_hash(bytes: &[u8], dst: &Path) -> Result<(u64, String), InstallerError> {
    let tmp_path = unique_tmp_path(dst);
    let write_res = (|| -> Result<(), InstallerError> {
        let mut writer = std::fs::File::create(&tmp_path).map_err(|source| InstallerError::Io {
            path: tmp_path.clone(),
            source,
        })?;
        writer
            .write_all(bytes)
            .map_err(|source| InstallerError::Io {
                path: tmp_path.clone(),
                source,
            })?;
        writer.sync_all().map_err(|source| InstallerError::Io {
            path: tmp_path.clone(),
            source,
        })?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(source) = std::fs::rename(&tmp_path, dst) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(InstallerError::Io {
            path: dst.to_path_buf(),
            source,
        });
    }

    let mut hasher = Sha256::new();
    hasher.update(bytes);
    Ok((bytes.len() as u64, digest_to_hex(&hasher.finalize())))
}

fn digest_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn read_manifest_version_best_effort(manifest_path: &Path) -> String {
    std::fs::read_to_string(manifest_path)
        .ok()
        .and_then(|s| serde_json::from_str::<InstallManifest>(&s).ok())
        .map(|m| m.bundle_version)
        .unwrap_or_else(|| "desconocida".to_string())
}

fn cleanup_empty_ancestors(stop_root: &Path, start: Option<&Path>) {
    let mut current = start.map(Path::to_path_buf);
    while let Some(dir) = current {
        if dir == stop_root {
            break;
        }
        if std::fs::remove_dir(&dir).is_err() {
            break;
        }
        current = dir.parent().map(Path::to_path_buf);
    }
}

fn remove_empty_dirs_bottom_up(root: &Path) {
    if !root.exists() {
        return;
    }
    let mut dirs: Vec<PathBuf> = WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_dir())
        .map(|e| e.into_path())
        .collect();
    // Más profundos primero
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for dir in dirs {
        let _ = std::fs::remove_dir(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_blocks_duplicate_performs_backup_and_clean_uninstall() {
        let game_dir = std::env::temp_dir().join("optimanager_test_installer_lifecycle");
        let _ = std::fs::remove_dir_all(&game_dir);
        std::fs::create_dir_all(&game_dir).unwrap();

        // Archivo original del juego que será reemplazado
        let orig_dlss = game_dir.join("nvngx_dlss.dll");
        std::fs::write(&orig_dlss, b"original-game-dlss-binary").unwrap();

        let req = InstallBundleRequest {
            target_dir: game_dir.clone(),
            bundle_version: "0.7.7-pre7".to_string(),
            preset_name: "Full Stack".to_string(),
            proxy_dll: "dxgi.dll".to_string(),
            profile_name: Some("balanced_quality".to_string()),
            components: vec![],
            files: vec![
                BundleFileSpec {
                    relative_target_path: PathBuf::from("nvngx_dlss.dll"),
                    payload: BundleFilePayload::InlineContent {
                        content: "new-dlss-3.8-binary".to_string(),
                    },
                    component_id: Some("dlss-runtime-dlls".to_string()),
                    component_version: Some("v3.8".to_string()),
                },
                BundleFileSpec {
                    relative_target_path: PathBuf::from("OptiScaler.ini"),
                    payload: BundleFilePayload::InlineContent {
                        content: "[Upscalers]\nDx12Upscaler=xess\n".to_string(),
                    },
                    component_id: Some("optiscaler".to_string()),
                    component_version: Some("0.7.7-pre7".to_string()),
                },
            ],
        };

        // 1. Instalar
        let installed = install_bundle(&req).expect("install must succeed");
        assert_eq!(installed.installed_files_count, 2);
        assert_eq!(installed.backed_up_files_count, 1);
        assert!(game_dir.join(MANIFEST_FILENAME).exists());
        assert!(game_dir.join(BACKUP_DIR_NAME).join("nvngx_dlss.dll").exists());
        assert_eq!(
            std::fs::read(&orig_dlss).unwrap(),
            b"new-dlss-3.8-binary"
        );

        // 2. Re-instalar encima debe bloquearse
        let err = install_bundle(&req).expect_err("duplicate install must be blocked");
        assert!(matches!(err, InstallerError::AlreadyInstalled { .. }));

        // 3. Desinstalar debe restaurar el original y dejar la carpeta limpia
        let uninstalled = uninstall_bundle(&game_dir).expect("uninstall must succeed");
        assert_eq!(uninstalled.removed_files.len(), 2);
        assert_eq!(uninstalled.restored_files.len(), 1);
        assert!(!game_dir.join(MANIFEST_FILENAME).exists());
        assert!(!game_dir.join(BACKUP_DIR_NAME).exists());
        assert!(!game_dir.join("OptiScaler.ini").exists());
        assert_eq!(
            std::fs::read(&orig_dlss).unwrap(),
            b"original-game-dlss-binary"
        );

        let _ = std::fs::remove_dir_all(&game_dir);
    }

    #[test]
    fn install_executes_automatic_rollback_on_mid_process_error() {
        let game_dir = std::env::temp_dir().join("optimanager_test_installer_rollback");
        let _ = std::fs::remove_dir_all(&game_dir);
        std::fs::create_dir_all(&game_dir).unwrap();

        let orig_xess = game_dir.join("libxess.dll");
        std::fs::write(&orig_xess, b"original-xess").unwrap();

        let req = InstallBundleRequest {
            target_dir: game_dir.clone(),
            bundle_version: "1.0.0".to_string(),
            preset_name: "Full Stack".to_string(),
            proxy_dll: "dxgi.dll".to_string(),
            profile_name: None,
            components: vec![],
            files: vec![
                BundleFileSpec {
                    relative_target_path: PathBuf::from("libxess.dll"),
                    payload: BundleFilePayload::InlineContent {
                        content: "new-xess".to_string(),
                    },
                    component_id: None,
                    component_version: None,
                },
                // Fuerza un error a mitad del proceso: archivo origen inexistente
                BundleFileSpec {
                    relative_target_path: PathBuf::from("dxgi.dll"),
                    payload: BundleFilePayload::FilePath {
                        source_path: game_dir.join("non_existent_optiscaler.dll"),
                    },
                    component_id: None,
                    component_version: None,
                },
            ],
        };

        let err = install_bundle(&req).expect_err("must fail and trigger rollback");
        assert!(matches!(err, InstallerError::RolledBack { .. }));

        // Verificar que `libxess.dll` volvió exactamente a su estado original y no quedaron rastros
        assert_eq!(std::fs::read(&orig_xess).unwrap(), b"original-xess");
        assert!(!game_dir.join("dxgi.dll").exists());
        assert!(!game_dir.join(MANIFEST_FILENAME).exists());
        assert!(!game_dir.join(BACKUP_DIR_NAME).exists());

        let _ = std::fs::remove_dir_all(&game_dir);
    }

    // ---------------------------------------------------------------------
    // Pruebas de integridad byte a byte
    // ---------------------------------------------------------------------
    use std::collections::BTreeMap;

    /// Foto exacta de un árbol: ruta relativa -> `Some(bytes)` si es archivo, `None` si es directorio.
    fn snapshot(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let mut map = BTreeMap::new();
        for entry in WalkDir::new(root).min_depth(1) {
            let entry = entry.unwrap();
            let rel = entry.path().strip_prefix(root).unwrap().to_path_buf();
            if entry.file_type().is_file() {
                map.insert(rel, Some(std::fs::read(entry.path()).unwrap()));
            } else {
                map.insert(rel, None);
            }
        }
        map
    }

    fn sha256_of(bytes: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(bytes);
        digest_to_hex(&h.finalize())
    }

    /// Crea `<tmp>/<name>/Game/Binaries/Win64` con un .exe y DLLs falsas.
    /// Devuelve `(sandbox_root, game_root, exe_dir)`; `sandbox_root` es único por test.
    fn make_fake_game(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let sandbox = std::env::temp_dir().join(format!(
            "optimanager_it_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&sandbox);
        let game_root = sandbox.join("Game");
        let exe_dir = game_root.join("Binaries").join("Win64");
        std::fs::create_dir_all(&exe_dir).unwrap();
        std::fs::create_dir_all(game_root.join("Content").join("Empty")).unwrap();

        std::fs::write(exe_dir.join("Game-Win64-Shipping.exe"), b"MZ\x90\x00fake-exe-bytes").unwrap();
        std::fs::write(exe_dir.join("dxgi.dll"), b"fake-reshade-dxgi").unwrap();
        std::fs::write(exe_dir.join("nvngx_dlss.dll"), b"fake-original-dlss-2.x").unwrap();
        std::fs::write(exe_dir.join("libxess.dll"), [0u8, 1, 2, 3, 254, 255]).unwrap();
        std::fs::write(game_root.join("Content").join("data.pak"), b"pak-data").unwrap();
        (sandbox, game_root, exe_dir)
    }

    /// Escribe archivos "de caché" falsos fuera del juego y devuelve sus rutas.
    fn make_fake_cache(sandbox: &Path) -> (PathBuf, PathBuf, PathBuf) {
        let cache = sandbox.join("cache");
        std::fs::create_dir_all(&cache).unwrap();
        let proxy = cache.join("OptiScaler.dll");
        let dlss = cache.join("nvngx_dlss_new.dll");
        let asi = cache.join("OptiPatcher.asi");
        std::fs::write(&proxy, vec![0xABu8; 200_000]).unwrap(); // > buffer de 64 KiB
        std::fs::write(&dlss, b"fake-new-dlss-3.10").unwrap();
        std::fs::write(&asi, b"fake-asi-plugin").unwrap();
        (proxy, dlss, asi)
    }

    fn file_spec(rel: &str, payload: BundleFilePayload) -> BundleFileSpec {
        BundleFileSpec {
            relative_target_path: PathBuf::from(rel),
            payload,
            component_id: Some("test".to_string()),
            component_version: Some("v1.2.3".to_string()),
        }
    }

    fn base_request(exe_dir: &Path, files: Vec<BundleFileSpec>) -> InstallBundleRequest {
        InstallBundleRequest {
            target_dir: exe_dir.to_path_buf(),
            bundle_version: "v1.2.3".to_string(),
            preset_name: "Full Stack".to_string(),
            proxy_dll: "dxgi.dll".to_string(),
            profile_name: Some("test".to_string()),
            components: vec![InstalledComponentInfo {
                component_id: "test".to_string(),
                repo: "owner/repo".to_string(),
                version_tag: "v1.2.3".to_string(),
            }],
            files,
        }
    }

    #[test]
    fn full_lifecycle_verifies_manifest_hashes_and_restores_byte_for_byte() {
        let (sandbox, _game_root, exe_dir) = make_fake_game("lifecycle");
        let (proxy_src, dlss_src, asi_src) = make_fake_cache(&sandbox);
        let before = snapshot(&sandbox);

        let ini = "[Upscalers]\nDx12Upscaler=xess\n";
        let req = base_request(
            &exe_dir,
            vec![
                file_spec("dxgi.dll", BundleFilePayload::FilePath { source_path: proxy_src.clone() }),
                file_spec("nvngx_dlss.dll", BundleFilePayload::FilePath { source_path: dlss_src.clone() }),
                file_spec("plugins/OptiPatcher.asi", BundleFilePayload::FilePath { source_path: asi_src.clone() }),
                file_spec("OptiScaler.ini", BundleFilePayload::InlineContent { content: ini.to_string() }),
            ],
        );

        // --- Instalación ---
        let result = install_bundle(&req).expect("install must succeed");
        assert_eq!(result.installed_files_count, 4);
        assert_eq!(result.backed_up_files_count, 2);

        // --- Manifiesto en disco ---
        let manifest_path = exe_dir.join(MANIFEST_FILENAME);
        assert!(manifest_path.is_file());
        let manifest: InstallManifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        assert_eq!(manifest.schema_version, MANIFEST_SCHEMA_VERSION);
        assert_eq!(manifest.bundle_version, "v1.2.3");
        assert_eq!(manifest.preset_name, "Full Stack");
        assert_eq!(manifest.proxy_dll, "dxgi.dll");
        assert_eq!(manifest.components.len(), 1);
        assert_eq!(manifest.files.len(), 4);
        assert!(manifest.installed_at_unix_secs > 0);

        // Cada entrada: hash == SHA-256 independiente del archivo instalado y de su origen
        let expected_sources: BTreeMap<&str, Vec<u8>> = BTreeMap::from([
            ("dxgi.dll", std::fs::read(&proxy_src).unwrap()),
            ("nvngx_dlss.dll", std::fs::read(&dlss_src).unwrap()),
            ("plugins/OptiPatcher.asi", std::fs::read(&asi_src).unwrap()),
            ("OptiScaler.ini", ini.as_bytes().to_vec()),
        ]);
        for entry in &manifest.files {
            let key = entry.relative_path.to_string_lossy().replace('\\', "/");
            let src_bytes = expected_sources.get(key.as_str()).expect("unexpected manifest entry");
            let installed_bytes = std::fs::read(exe_dir.join(&entry.relative_path)).unwrap();
            assert_eq!(&installed_bytes, src_bytes, "contenido instalado distinto: {key}");
            assert_eq!(entry.sha256, sha256_of(&installed_bytes), "hash incorrecto: {key}");
            assert_eq!(entry.size_bytes, installed_bytes.len() as u64);
            assert_eq!(entry.component_version.as_deref(), Some("v1.2.3"));
            assert_eq!(entry.sha256.len(), 64);
        }

        // Archivos reemplazados: marcados y con backup idéntico al original
        let replaced: Vec<_> = manifest.files.iter().filter(|e| e.replaced_original).collect();
        assert_eq!(replaced.len(), 2);
        assert_eq!(
            std::fs::read(exe_dir.join(BACKUP_DIR_NAME).join("dxgi.dll")).unwrap(),
            b"fake-reshade-dxgi"
        );
        assert_eq!(
            std::fs::read(exe_dir.join(BACKUP_DIR_NAME).join("nvngx_dlss.dll")).unwrap(),
            b"fake-original-dlss-2.x"
        );
        // Archivos nuevos: sin backup
        assert!(manifest.files.iter().any(|e| !e.replaced_original && e.backup_relative_path.is_none()));
        // Lo que no se tocó sigue igual
        assert_eq!(std::fs::read(exe_dir.join("libxess.dll")).unwrap(), [0u8, 1, 2, 3, 254, 255]);

        // read_manifest coincide con lo escrito
        let via_api = read_manifest(&exe_dir).unwrap().expect("manifest present");
        assert_eq!(via_api.files.len(), 4);

        // Reinstalar encima está bloqueado y no altera nada
        let mid = snapshot(&sandbox);
        assert!(matches!(install_bundle(&req), Err(InstallerError::AlreadyInstalled { .. })));
        assert_eq!(mid, snapshot(&sandbox), "un install bloqueado no debe tocar el disco");

        // --- Desinstalación ---
        let un = uninstall_bundle(&exe_dir).expect("uninstall must succeed");
        assert_eq!(un.removed_files.len(), 4);
        assert_eq!(un.restored_files.len(), 2);
        assert!(un.missing_files.is_empty());

        // Byte por byte idéntico al inicio (incluye directorios vacíos: sin `plugins/` ni `_opti_backup/`)
        assert_eq!(before, snapshot(&sandbox));
        assert!(read_manifest(&exe_dir).unwrap().is_none());

        let _ = std::fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn mid_install_failure_rolls_back_to_identical_state() {
        let (sandbox, _game_root, exe_dir) = make_fake_game("rollback_missing_src");
        let (proxy_src, dlss_src, asi_src) = make_fake_cache(&sandbox);
        let before = snapshot(&sandbox);

        // 3 archivos se instalan bien (2 con backup, 1 en carpeta nueva) y el 4º falla.
        let req = base_request(
            &exe_dir,
            vec![
                file_spec("dxgi.dll", BundleFilePayload::FilePath { source_path: proxy_src }),
                file_spec("nvngx_dlss.dll", BundleFilePayload::FilePath { source_path: dlss_src }),
                file_spec("plugins/deep/OptiPatcher.asi", BundleFilePayload::FilePath { source_path: asi_src }),
                file_spec(
                    "libxess.dll",
                    BundleFilePayload::FilePath { source_path: sandbox.join("cache").join("no_existe.dll") },
                ),
            ],
        );

        let err = install_bundle(&req).expect_err("must fail");
        match err {
            InstallerError::RolledBack { cause, .. } => assert!(cause.contains("no_existe.dll")),
            other => panic!("se esperaba RolledBack, se obtuvo: {other:?}"),
        }

        assert_eq!(before, snapshot(&sandbox), "el rollback debe dejar todo idéntico");
        assert!(!exe_dir.join(MANIFEST_FILENAME).exists());
        assert!(!exe_dir.join(BACKUP_DIR_NAME).exists());
        assert!(!exe_dir.join("plugins").exists());

        let _ = std::fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn unsafe_path_failure_rolls_back_and_never_writes_outside_target() {
        let (sandbox, _game_root, exe_dir) = make_fake_game("rollback_traversal");
        let (proxy_src, _dlss, _asi) = make_fake_cache(&sandbox);
        let before = snapshot(&sandbox);

        let req = base_request(
            &exe_dir,
            vec![
                file_spec("dxgi.dll", BundleFilePayload::FilePath { source_path: proxy_src }),
                file_spec(
                    "../../escape.dll",
                    BundleFilePayload::InlineContent { content: "evil".to_string() },
                ),
            ],
        );

        assert!(matches!(install_bundle(&req), Err(InstallerError::RolledBack { .. })));
        assert_eq!(before, snapshot(&sandbox));
        assert!(!sandbox.join("Game").join("escape.dll").exists());

        let _ = std::fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn case_insensitive_replacement_keeps_original_casing_after_uninstall() {
        let (sandbox, _game_root, exe_dir) = make_fake_game("casing");
        // Sustituimos el dxgi.dll por uno en mayúsculas, como en ext4/btrfs con mods antiguos.
        std::fs::remove_file(exe_dir.join("dxgi.dll")).unwrap();
        std::fs::write(exe_dir.join("DXGI.DLL"), b"UPPERCASE-RESHADE").unwrap();
        let before = snapshot(&sandbox);

        let req = base_request(
            &exe_dir,
            vec![file_spec(
                "dxgi.dll",
                BundleFilePayload::InlineContent { content: "optiscaler-proxy".to_string() },
            )],
        );
        let res = install_bundle(&req).expect("install must succeed");
        assert_eq!(res.backed_up_files_count, 1, "debe respaldar DXGI.DLL aunque el nombre difiera en casing");
        assert_eq!(
            std::fs::read(exe_dir.join(BACKUP_DIR_NAME).join("DXGI.DLL")).unwrap(),
            b"UPPERCASE-RESHADE"
        );

        uninstall_bundle(&exe_dir).expect("uninstall must succeed");
        assert_eq!(before, snapshot(&sandbox));

        let _ = std::fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn portable_pack_export_builds_frankenstein_layout_and_toggles_setup_bat() {
        let sandbox = std::env::temp_dir().join(format!(
            "optimanager_it_portable_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&sandbox);
        std::fs::create_dir_all(&sandbox).unwrap();

        let files = vec![
            file_spec(
                "OptiScaler.dll",
                BundleFilePayload::InlineContent { content: "optiscaler-nightly-v10".to_string() },
            ),
            file_spec(
                "OptiScaler.ini",
                BundleFilePayload::InlineContent { content: "[Upscalers]\nDx12Upscaler=xess\n".to_string() },
            ),
            file_spec(
                "OptiScaler/custom/DittoSR/DittoSR.dll",
                BundleFilePayload::InlineContent { content: "dittosr".to_string() },
            ),
            file_spec(
                "OptiScaler/plugins/OptiPatcher.asi",
                BundleFilePayload::InlineContent { content: "optipatcher".to_string() },
            ),
            file_spec(
                "OptiScaler/libxess.dll",
                BundleFilePayload::InlineContent { content: "xess".to_string() },
            ),
        ];

        // 1. Con setup_windows.bat incluido
        let with_bat = export_portable_pack_files(&sandbox, &files, true, &|_| {})
            .expect("portable export with bat must succeed");
        assert!(with_bat.included_setup_bat);
        assert_eq!(with_bat.files_exported, 6);
        assert!(with_bat.pack_dir.join("OptiScaler.dll").is_file());
        assert!(with_bat.pack_dir.join("OptiScaler.ini").is_file());
        assert!(with_bat.pack_dir.join("setup_windows.bat").is_file());
        assert!(with_bat.pack_dir.join("OptiScaler/custom/DittoSR/DittoSR.dll").is_file());
        assert!(with_bat.pack_dir.join("OptiScaler/plugins/OptiPatcher.asi").is_file());
        assert!(with_bat.pack_dir.join("OptiScaler/libxess.dll").is_file());

        // 2. Sin setup_windows.bat
        let without_bat = export_portable_pack_files(&sandbox, &files, false, &|_| {})
            .expect("portable export without bat must succeed");
        assert!(!without_bat.included_setup_bat);
        assert_eq!(without_bat.files_exported, 5);
        assert!(!without_bat.pack_dir.join("setup_windows.bat").exists());

        let _ = std::fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn uninstall_removes_runtime_mod_dirs_and_preserves_preexisting_game_dirs() {
        let (sandbox, _game_root, exe_dir) = make_fake_game("runtime_cleanup");

        // Carpetas preexistentes del juego que JAMÁS deben tocarse
        std::fs::create_dir_all(exe_dir.join("licenses")).unwrap();
        std::fs::write(exe_dir.join("licenses").join("game_license.txt"), b"keep-me").unwrap();
        std::fs::create_dir_all(exe_dir.join("streamline")).unwrap();
        std::fs::write(exe_dir.join("streamline").join("orig_sl.dll"), b"orig-sl").unwrap();

        let before = snapshot(&sandbox);

        let req = base_request(
            &exe_dir,
            vec![
                file_spec(
                    "dxgi.dll",
                    BundleFilePayload::InlineContent { content: "opti-proxy".to_string() },
                ),
                file_spec(
                    "OptiScaler/custom/NoExcuse-FG/noexcuse.dll",
                    BundleFilePayload::InlineContent { content: "noexcuse".to_string() },
                ),
                file_spec(
                    "OptiScaler/plugins/MFGUnlocker.asi",
                    BundleFilePayload::InlineContent { content: "mfg-asi".to_string() },
                ),
            ],
        );

        install_bundle(&req).expect("install must succeed");

        // Simular que el usuario jugó y los mods crearon logs/configs/cachés en tiempo de ejecución
        std::fs::write(
            exe_dir.join("OptiScaler/custom/NoExcuse-FG/runtime_shaders.cache"),
            b"runtime-cache",
        )
        .unwrap();
        std::fs::write(exe_dir.join("OptiScaler/OptiScaler.log"), b"log").unwrap();
        std::fs::create_dir_all(exe_dir.join("MFG-Unlocker")).unwrap();
        std::fs::write(exe_dir.join("MFG-Unlocker/MFGUnlocker.ini"), b"[MFG]").unwrap();

        uninstall_bundle(&exe_dir).expect("uninstall must succeed");

        assert!(!exe_dir.join("OptiScaler").exists(), "OptiScaler/ debe desaparecer");
        assert!(!exe_dir.join("MFG-Unlocker").exists(), "MFG-Unlocker/ debe desaparecer");
        assert_eq!(
            std::fs::read(exe_dir.join("licenses/game_license.txt")).unwrap(),
            b"keep-me"
        );
        assert_eq!(
            std::fs::read(exe_dir.join("streamline/orig_sl.dll")).unwrap(),
            b"orig-sl"
        );
        assert_eq!(before, snapshot(&sandbox));

        let _ = std::fs::remove_dir_all(&sandbox);
    }
}
