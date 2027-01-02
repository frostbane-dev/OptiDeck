use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PathError {
    #[error("No se pudieron resolver los directorios de usuario del sistema operativo")]
    ProjectDirsUnavailable,

    #[error("Error de E/S preparando el directorio '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

fn default_language() -> String {
    "es".to_string()
}

/// Preferencias persistentes de usuario almacenadas en `<config_dir>/settings.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// Carpeta personalizada elegida por el usuario para descargas y caché de mods.
    #[serde(default)]
    pub custom_cache_dir: Option<PathBuf>,
    /// Idioma de la interfaz (`"es"` o `"en"`).
    #[serde(default = "default_language")]
    pub language: String,
    /// Token personal de GitHub (PAT) opcional para subir el límite de 60 a 5,000 req/h.
    #[serde(default)]
    pub github_token: Option<String>,
    /// Ruta a un `OptiScaler.dll` custom importado (override sobre la nightly oficial).
    #[serde(default)]
    pub custom_optiscaler_dll: Option<PathBuf>,
    /// Canal/fuente seleccionado para OptiScaler desde `sources.json` (por defecto `"official-nightly"`).
    #[serde(default)]
    pub optiscaler_channel: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            custom_cache_dir: None,
            language: default_language(),
            github_token: None,
            custom_optiscaler_dll: None,
            optiscaler_channel: None,
        }
    }
}

/// Rutas multiplataforma de OptiDeck construidas exclusivamente con `PathBuf`.
///
/// - Windows 11 (por defecto si no hay `custom_cache_dir` en `settings.json`):
///   - `config_dir`: `%APPDATA%\optideck\OptiDeck\config`
///   - `cache_dir`:  `%LOCALAPPDATA%\optideck\OptiDeck\cache`
/// - Linux / Proton (XDG):
///   - `config_dir`: `$XDG_CONFIG_HOME/optideck` (`~/.config/optideck`)
///   - `cache_dir`:  `$XDG_CACHE_HOME/optideck` (`~/.cache/optideck`)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub sources_file: PathBuf,
    pub custom_mods_file: PathBuf,
    pub settings_file: PathBuf,
    pub ini_presets_file: PathBuf,
    pub global_ini_profile_file: PathBuf,
    pub dll_vault_dir: PathBuf,
    pub dll_vault_index_file: PathBuf,
    pub game_dll_overrides_file: PathBuf,
    pub game_exe_overrides_file: PathBuf,
    pub packages_cache_dir: PathBuf,
    pub cache_manifest_file: PathBuf,
}

fn project_dirs() -> Result<ProjectDirs, PathError> {
    ProjectDirs::from("com", "optideck", "OptiDeck").ok_or(PathError::ProjectDirsUnavailable)
}

fn migrate_legacy_config_files(legacy_config_dir: &Path, new_config_dir: &Path) {
    if new_config_dir.exists() || !legacy_config_dir.exists() {
        return;
    }

    const MIGRATABLE_FILES: [&str; 2] = ["settings.json", "sources.json"];
    let to_copy: Vec<_> = MIGRATABLE_FILES
        .iter()
        .map(|name| (legacy_config_dir.join(name), new_config_dir.join(name)))
        .filter(|(src, _)| src.is_file())
        .collect();

    if to_copy.is_empty() {
        return;
    }

    if std::fs::create_dir_all(new_config_dir).is_err() {
        return;
    }

    for (src, dst) in to_copy {
        if !dst.exists() {
            let _ = std::fs::copy(&src, &dst);
        }
    }
}

fn migrate_legacy_config_if_needed(new_config_dir: &Path) {
    if let Some(legacy) = ProjectDirs::from("com", "optimanager", "OptiManager") {
        migrate_legacy_config_files(legacy.config_dir(), new_config_dir);
    }
}

impl AppPaths {
    /// Resuelve todas las rutas persistentes usando `directories::ProjectDirs`
    /// y aplica `custom_cache_dir` de `settings.json` si el usuario configuró uno.
    pub fn resolve() -> Result<Self, PathError> {
        let proj = project_dirs()?;

        let config_dir = proj.config_dir().to_path_buf();
        migrate_legacy_config_if_needed(&config_dir);

        let default_cache_dir = proj.cache_dir().to_path_buf();
        let settings_file = config_dir.join("settings.json");

        let custom_cache = std::fs::read_to_string(&settings_file)
            .ok()
            .and_then(|raw| serde_json::from_str::<AppSettings>(&raw).ok())
            .and_then(|s| s.custom_cache_dir)
            .filter(|p| !p.as_os_str().is_empty());

        let cache_dir = custom_cache.unwrap_or(default_cache_dir);
        Ok(Self::from_roots(config_dir, cache_dir))
    }

    /// Lee `settings.json` desde `<config_dir>/settings.json` o devuelve los valores por defecto.
    pub fn load_settings() -> AppSettings {
        let Ok(proj) = project_dirs() else {
            return AppSettings::default();
        };
        let config_dir = proj.config_dir();
        migrate_legacy_config_if_needed(config_dir);
        let settings_file = config_dir.join("settings.json");
        std::fs::read_to_string(&settings_file)
            .ok()
            .and_then(|raw| serde_json::from_str::<AppSettings>(&raw).ok())
            .unwrap_or_default()
    }

    /// Persiste `AppSettings` en `<config_dir>/settings.json` de forma atómica.
    pub fn save_settings(settings: &AppSettings) -> Result<(), PathError> {
        let proj = project_dirs()?;
        let config_dir = proj.config_dir().to_path_buf();
        migrate_legacy_config_if_needed(&config_dir);
        std::fs::create_dir_all(&config_dir).map_err(|source| PathError::Io {
            path: config_dir.clone(),
            source,
        })?;
        let settings_file = config_dir.join("settings.json");
        let serialized = serde_json::to_string_pretty(settings).map_err(|err| PathError::Io {
            path: settings_file.clone(),
            source: std::io::Error::new(std::io::ErrorKind::InvalidData, err),
        })?;

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp_file = config_dir.join(format!(
            ".settings.json.{}.{}.tmp",
            std::process::id(),
            nanos
        ));

        let write_result = (|| -> std::io::Result<()> {
            use std::io::Write;
            let mut file = std::fs::File::create(&tmp_file)?;
            file.write_all(serialized.as_bytes())?;
            file.sync_all()?;
            Ok(())
        })();

        if let Err(source) = write_result {
            let _ = std::fs::remove_file(&tmp_file);
            return Err(PathError::Io {
                path: tmp_file,
                source,
            });
        }

        if let Err(source) = std::fs::rename(&tmp_file, &settings_file) {
            let _ = std::fs::remove_file(&tmp_file);
            return Err(PathError::Io {
                path: settings_file,
                source,
            });
        }
        Ok(())
    }

    /// Guarda o restablece (`None`) la carpeta personalizada de caché en `settings.json`
    /// preservando el resto de ajustes (como `language`) y devuelve el nuevo `AppPaths` resuelto.
    pub fn save_custom_cache_dir(custom_dir: Option<PathBuf>) -> Result<Self, PathError> {
        let mut settings = Self::load_settings();
        settings.custom_cache_dir = custom_dir.filter(|p| !p.as_os_str().is_empty());
        Self::save_settings(&settings)?;

        let resolved = Self::resolve()?;
        std::fs::create_dir_all(&resolved.packages_cache_dir).map_err(|source| PathError::Io {
            path: resolved.packages_cache_dir.clone(),
            source,
        })?;
        Ok(resolved)
    }

    /// Guarda el idioma (`"es"` o `"en"`) en `settings.json`.
    pub fn save_language(language: &str) -> Result<String, PathError> {
        let normalized = if language.eq_ignore_ascii_case("en") {
            "en".to_string()
        } else {
            "es".to_string()
        };
        let mut settings = Self::load_settings();
        settings.language = normalized.clone();
        Self::save_settings(&settings)?;
        Ok(normalized)
    }

    /// Guarda o elimina (`None`/vacío) el GitHub Token (PAT) en `settings.json`.
    pub fn save_github_token(token: Option<String>) -> Result<bool, PathError> {
        let cleaned = token
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        let has_token = cleaned.is_some();
        let mut settings = Self::load_settings();
        settings.github_token = cleaned;
        Self::save_settings(&settings)?;
        Ok(has_token)
    }

    /// Guarda o elimina (`None`) la ruta al `OptiScaler.dll` custom en `settings.json`.
    pub fn save_custom_optiscaler_dll(path: Option<PathBuf>) -> Result<Option<PathBuf>, PathError> {
        let cleaned = path.filter(|p| !p.as_os_str().is_empty());
        let mut settings = Self::load_settings();
        settings.custom_optiscaler_dll = cleaned.clone();
        Self::save_settings(&settings)?;
        Ok(cleaned)
    }

    /// Guarda o restablece (`None`) el canal activo de OptiScaler en `settings.json`.
    pub fn save_optiscaler_channel(channel_id: Option<String>) -> Result<Option<String>, PathError> {
        let cleaned = channel_id
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());
        let mut settings = Self::load_settings();
        settings.optiscaler_channel = cleaned.clone();
        Self::save_settings(&settings)?;
        Ok(cleaned)
    }

    /// Construye `AppPaths` a partir de raíces explícitas `PathBuf` (útil para modo portable o tests).
    pub fn from_roots(config_dir: PathBuf, cache_dir: PathBuf) -> Self {
        let sources_file = config_dir.join("sources.json");
        let custom_mods_file = config_dir.join("custom_mods.json");
        let settings_file = config_dir.join("settings.json");
        let ini_presets_file = config_dir.join("ini_presets.json");
        let global_ini_profile_file = config_dir.join("global_ini_profile.json");
        let dll_vault_dir = cache_dir.join("dll_vault");
        let dll_vault_index_file = config_dir.join("dll_vault.json");
        let game_dll_overrides_file = config_dir.join("game_dll_overrides.json");
        let game_exe_overrides_file = config_dir.join("game_exe_overrides.json");
        let packages_cache_dir = cache_dir.join("packages");
        let cache_manifest_file = cache_dir.join("cache_manifest.json");

        Self {
            config_dir,
            cache_dir,
            sources_file,
            custom_mods_file,
            settings_file,
            ini_presets_file,
            global_ini_profile_file,
            dll_vault_dir,
            dll_vault_index_file,
            game_dll_overrides_file,
            game_exe_overrides_file,
            packages_cache_dir,
            cache_manifest_file,
        }
    }

    /// Crea de forma asíncrona los directorios base de configuración y caché si no existen.
    pub async fn ensure_dirs(&self) -> Result<(), PathError> {
        for dir in [&self.config_dir, &self.cache_dir, &self.packages_cache_dir] {
            tokio::fs::create_dir_all(dir)
                .await
                .map_err(|source| PathError::Io {
                    path: dir.clone(),
                    source,
                })?;
        }
        Ok(())
    }

    /// Devuelve la ruta `PathBuf` del directorio de caché para un componente y tag concretos.
    pub fn component_tag_cache_dir(&self, component_id: &str, tag_name: &str) -> PathBuf {
        let safe_id = sanitize_path_segment(component_id);
        let safe_tag = sanitize_path_segment(tag_name);
        self.packages_cache_dir.join(safe_id).join(safe_tag)
    }
}

/// Limpia caracteres no válidos en sistemas de archivos Windows (NTFS) y Linux (ext4/btrfs)
/// para segmentos individuales de ruta antes de insertarlos en un `PathBuf`.
pub fn sanitize_path_segment(raw: &str) -> String {
    let sanitized: String = raw
        .trim()
        .chars()
        .map(|ch| match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();

    let trimmed = sanitized.trim_matches('.').trim();
    if trimmed.is_empty() {
        "unnamed".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("optideck_paths_test_{name}_{nanos}"))
    }

    #[test]
    fn migrates_legacy_settings_and_sources_when_new_dir_missing() {
        let root = unique_temp_dir("copy");
        let legacy = root.join("OptiManager").join("config");
        let new_dir = root.join("OptiDeck").join("config");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("settings.json"), r#"{"language":"en"}"#).unwrap();
        std::fs::write(legacy.join("sources.json"), r#"{"version":1}"#).unwrap();

        migrate_legacy_config_files(&legacy, &new_dir);

        assert_eq!(
            std::fs::read_to_string(new_dir.join("settings.json")).unwrap(),
            r#"{"language":"en"}"#
        );
        assert_eq!(
            std::fs::read_to_string(new_dir.join("sources.json")).unwrap(),
            r#"{"version":1}"#
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn does_not_overwrite_when_new_dir_already_exists() {
        let root = unique_temp_dir("existing");
        let legacy = root.join("OptiManager").join("config");
        let new_dir = root.join("OptiDeck").join("config");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::create_dir_all(&new_dir).unwrap();
        std::fs::write(legacy.join("settings.json"), r#"{"language":"en"}"#).unwrap();
        std::fs::write(legacy.join("sources.json"), r#"{"version":1}"#).unwrap();
        std::fs::write(new_dir.join("settings.json"), r#"{"language":"es"}"#).unwrap();

        migrate_legacy_config_files(&legacy, &new_dir);

        assert_eq!(
            std::fs::read_to_string(new_dir.join("settings.json")).unwrap(),
            r#"{"language":"es"}"#
        );
        assert!(!new_dir.join("sources.json").exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}
