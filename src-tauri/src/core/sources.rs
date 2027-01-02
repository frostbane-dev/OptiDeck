use crate::core::paths::{AppPaths, PathError};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Semilla embebida en tiempo de compilación desde el archivo `sources.json` editable en la raíz.
pub const DEFAULT_SOURCES_JSON: &str = include_str!("../../../sources.json");

/// Nombre e ID canónicos del preset completo requerido por OptiManager.
pub const FULL_STACK_PRESET_ID: &str = "full-stack";
pub const FULL_STACK_PRESET_NAME: &str = "Full Stack";

#[derive(Debug, Error)]
pub enum SourcesError {
    #[error(transparent)]
    Path(#[from] PathError),

    #[error("Error leyendo/escribiendo catálogo en '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Formato JSON inválido en catálogo '{path}': {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("Validación de catálogo fallida: {0}")]
    Validation(String),

    #[error("Componente no encontrado: '{0}'")]
    ComponentNotFound(String),

    #[error("Preset no encontrado: '{0}'")]
    PresetNotFound(String),
}

/// Categorías funcionales de componentes gestionados por OptiManager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentCategory {
    /// OptiScaler (repositorio principal o fork alternativo configurable).
    UpscalerCore,
    /// Nukem's dlssg-to-fsr3 / Multi Frame Generation.
    FrameGeneration,
    /// Librerías Intel XeSS / XeSS-FG / XeSS MFG.
    #[serde(rename = "xess_library")]
    XeSSLibrary,
    /// DLLs de DLSS, OptiPatcher y mods comunitarios.
    DlssAndMods,
}

/// Reglas declarativas para elegir el archivo correcto dentro de los assets de un GitHub Release.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AssetFilter {
    /// Extensiones aceptadas en orden de prioridad (ej. `[".7z", ".zip"]`).
    #[serde(default)]
    pub preferred_extensions: Vec<String>,

    /// Subcadenas (case-insensitive) que el nombre del asset debe contener (si no está vacío, basta con coincidir una).
    #[serde(default)]
    pub name_contains: Vec<String>,

    /// Subcadenas (case-insensitive) que descartan un asset (ej. `"pdb"`, `"sdk"`, `"symbols"`).
    #[serde(default)]
    pub exclude_contains: Vec<String>,
}

/// Canal/fuente seleccionable en GitHub Releases (ej. Official Nightly, Official Stable o fork en `sources.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubChannel {
    pub id: String,
    pub label: String,
    pub repo: String,
    #[serde(default = "default_true")]
    pub include_prereleases: bool,
    #[serde(default)]
    pub tag_pin: Option<String>,
}

/// Configuración del origen en GitHub Releases para un componente.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubSourceConfig {
    /// Repositorio activo en formato `"owner/repo"` (editable libremente para apuntar a cualquier fork).
    pub repo: String,

    /// Lista opcional de forks o repositorios alternativos conocidos para conmutación rápida.
    #[serde(default)]
    pub known_forks: Vec<String>,

    /// Lista opcional de canales/fuentes seleccionables desde la interfaz.
    #[serde(default)]
    pub channels: Vec<GitHubChannel>,

    /// Si se define (ej. `"v0.7.7-pre7"`), fija la descarga a ese tag específico en lugar de la última release.
    #[serde(default)]
    pub tag_pin: Option<String>,

    /// Permite considerar pre-releases / nightlies de GitHub (imprescindible para builds pre-release de OptiScaler).
    #[serde(default)]
    pub include_prereleases: bool,

    /// Filtros de selección de paquete dentro de la release.
    #[serde(default)]
    pub asset_filter: AssetFilter,
}

impl GitHubSourceConfig {
    /// Valida y separa `"owner/repo"` en `(owner, repo_name)`.
    pub fn split_owner_repo(&self) -> Result<(&str, &str), SourcesError> {
        validate_owner_repo(&self.repo)
    }
}

/// Tipo de fuente del componente: descarga desde GitHub Releases o importación local opcional.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    #[serde(rename = "github")]
    GitHub,
    LocalImport,
}

impl Default for SourceType {
    fn default() -> Self {
        Self::GitHub
    }
}

/// Pistas de búsqueda para importar un mod desde una carpeta local (ej. `OptiScaler/custom/`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalImportConfig {
    /// Nombres de subcarpeta a buscar (case-insensitive), ej. `["DeltaFG31"]`.
    #[serde(default)]
    pub folder_hints: Vec<String>,
    /// Nombres de archivo suelto a buscar (case-insensitive), ej. `["dlss-enabler-headless.dll"]`.
    #[serde(default)]
    pub file_hints: Vec<String>,
    /// Ruta local importada manualmente (si el usuario ya importó este componente).
    #[serde(default)]
    pub local_path: Option<PathBuf>,
}

/// Definición modular de un componente descargable o importable en local.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentSource {
    pub id: String,
    pub name: String,
    pub category: ComponentCategory,
    pub description: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub source_type: SourceType,
    /// Subdirectorio destino relativo dentro de la carpeta del juego (ej. `"OptiScaler/custom/DittoSR"`).
    #[serde(default)]
    pub install_subdir: Option<String>,
    #[serde(default)]
    pub github: Option<GitHubSourceConfig>,
    #[serde(default)]
    pub local_import: Option<LocalImportConfig>,
    /// Archivos clave esperados tras la extracción (DLLs, ASI, INI) para fases posteriores de despliegue.
    #[serde(default)]
    pub expected_files: Vec<String>,
    /// `true` para mods personalizados añadidos por el usuario (persistidos en `custom_mods.json`).
    #[serde(default)]
    pub user_custom: bool,
}

/// Datos enviados desde el modal "+ Add custom mod" para registrar un mod de GitHub personalizado.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomModInput {
    pub name: String,
    pub repo: String,
    pub install_subdir: String,
    #[serde(default)]
    pub asset_pattern: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

impl ComponentSource {
    /// Devuelve la configuración efectiva de GitHub aplicando `active_channel_id` si el componente
    /// es `optiscaler` y el canal está definido en `github.channels`.
    pub fn effective_github(&self, active_channel_id: Option<&str>) -> Option<GitHubSourceConfig> {
        let gh = self.github.as_ref()?;
        if self.id.eq_ignore_ascii_case("optiscaler") {
            if let Some(cid) = active_channel_id.map(str::trim).filter(|s| !s.is_empty()) {
                if let Some(ch) = gh.channels.iter().find(|c| c.id.eq_ignore_ascii_case(cid)) {
                    let mut effective = gh.clone();
                    effective.repo = ch.repo.clone();
                    effective.include_prereleases = ch.include_prereleases;
                    effective.tag_pin = ch.tag_pin.clone();
                    return Some(effective);
                }
                eprintln!(
                    "[OptiDeck][warn] Canal de OptiScaler '{}' no encontrado en sources.json; usando repositorio por defecto '{}'",
                    cid, gh.repo
                );
            }
        }
        Some(gh.clone())
    }
}

fn default_true() -> bool {
    true
}

/// Agrupación de componentes instalables/descargables conjuntamente (ej. `"Full Stack"`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub component_ids: Vec<String>,
}

/// Estructura raíz del archivo editable `sources.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourcesCatalog {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub catalog_name: String,
    pub components: Vec<ComponentSource>,
    pub presets: Vec<ComponentPreset>,
}

fn default_schema_version() -> u32 {
    1
}

impl SourcesCatalog {
    /// Parsea y valida el catálogo por defecto embebido desde `sources.json`.
    pub fn default_bundled() -> Result<Self, SourcesError> {
        let catalog: Self = serde_json::from_str(DEFAULT_SOURCES_JSON).map_err(|source| {
            SourcesError::Json {
                path: PathBuf::from("<bundled:sources.json>"),
                source,
            }
        })?;
        catalog.validate()?;
        Ok(catalog)
    }

    /// Carga el catálogo editable desde `custom_path` o desde el directorio persistente del usuario (`AppPaths`).
    ///
    /// Orden de resolución (usando `PathBuf` en todo momento):
    /// 1. Si se proporciona `custom_path`, lo carga (o inicializa si no existe).
    /// 2. Si existe un `sources.json` local en el directorio de trabajo/ejecutable (modo desarrollo o portable), lo utiliza.
    /// 3. En caso contrario, usa `AppPaths::resolve()?.sources_file`, creándolo con la plantilla base si aún no existe.
    pub async fn load_or_init(
        custom_path: Option<PathBuf>,
    ) -> Result<(Self, PathBuf), SourcesError> {
        if let Some(target_path) = custom_path {
            if tokio::fs::try_exists(&target_path).await.unwrap_or(false) {
                let catalog = Self::load_from_path(&target_path).await?;
                return Ok((catalog, target_path));
            }
            let catalog = Self::default_bundled()?;
            catalog.save_to_path(&target_path).await?;
            return Ok((catalog, target_path));
        }

        // Modo portable: `sources.json` junto al .exe. Si no es válido se ignora y se usa la config de usuario.
        if let Some(portable_path) = detect_local_editable_sources().await {
            if let Ok(catalog) = Self::load_from_path(&portable_path).await {
                return Ok((catalog, portable_path));
            }
        }

        let app_paths = AppPaths::resolve()?;
        app_paths.ensure_dirs().await?;
        let user_sources_path = app_paths.sources_file;

        if !tokio::fs::try_exists(&user_sources_path)
            .await
            .unwrap_or(false)
        {
            let default_catalog = Self::default_bundled()?;
            default_catalog.save_to_path(&user_sources_path).await?;
            return Ok((default_catalog, user_sources_path));
        }

        let mut catalog = Self::load_from_path(&user_sources_path).await?;
        let mut migrated = false;

        // Migración automática a schema_version 3: cambiar OptiScaler por defecto al repo Nightly (v10.0)
        if catalog.schema_version < 3 {
            if let Some(opti) = catalog
                .components
                .iter_mut()
                .find(|c| c.id.eq_ignore_ascii_case("optiscaler"))
            {
                if let Some(gh) = opti.github.as_mut() {
                    if gh.repo.eq_ignore_ascii_case("optiscaler/OptiScaler") {
                        gh.repo = "optiscaler/OptiScaler-nightly".to_string();
                        gh.include_prereleases = true;
                        if !gh
                            .known_forks
                            .iter()
                            .any(|f| f.eq_ignore_ascii_case("optiscaler/OptiScaler-nightly"))
                        {
                            gh.known_forks
                                .insert(0, "optiscaler/OptiScaler-nightly".to_string());
                        }
                    }
                }
            }
            catalog.schema_version = 3;
            migrated = true;
        }

        // Migración automática a schema_version 4: añadir XeSS Multi Frame Gen (dlssg_to_xefg)
        if catalog.schema_version < 4 {
            if let Ok(bundled) = Self::default_bundled() {
                if let Some(xefg) = bundled.get_component("dlssg_to_xefg").cloned() {
                    // Sustituir `xefg-custom` local anterior si existía, o insertar `dlssg_to_xefg`
                    catalog
                        .components
                        .retain(|c| !c.id.eq_ignore_ascii_case("xefg-custom"));
                    if !catalog
                        .components
                        .iter()
                        .any(|c| c.id.eq_ignore_ascii_case("dlssg_to_xefg"))
                    {
                        catalog.components.push(xefg);
                    }
                }
                for preset in &mut catalog.presets {
                    preset
                        .component_ids
                        .retain(|id| !id.eq_ignore_ascii_case("xefg-custom"));
                    if (preset.id.eq_ignore_ascii_case("standard")
                        || preset.id.eq_ignore_ascii_case("full-stack"))
                        && !preset
                            .component_ids
                            .iter()
                            .any(|id| id.eq_ignore_ascii_case("dlssg_to_xefg"))
                    {
                        preset.component_ids.push("dlssg_to_xefg".to_string());
                    }
                }
                catalog.schema_version = 4;
                migrated = true;
            }
        }

        // Migración automática a schema_version 5: añadir MFG Unlocker (dashdogy/MFG-Unlocker)
        if catalog.schema_version < 5 {
            if let Ok(bundled) = Self::default_bundled() {
                if let Some(mfg) = bundled.get_component("mfg-unlocker").cloned() {
                    if !catalog
                        .components
                        .iter()
                        .any(|c| c.id.eq_ignore_ascii_case("mfg-unlocker"))
                    {
                        catalog.components.push(mfg);
                    }
                }
                for preset in &mut catalog.presets {
                    if preset.id.eq_ignore_ascii_case("full-stack")
                        && !preset
                            .component_ids
                            .iter()
                            .any(|id| id.eq_ignore_ascii_case("mfg-unlocker"))
                    {
                        preset.component_ids.push("mfg-unlocker".to_string());
                    }
                }
                catalog.schema_version = 5;
                migrated = true;
            }
        }

        // Migración automática a schema_version 6: añadir NVIDIA Streamline SDK (`OptiScaler/streamline/`)
        // y mover `dlss-runtime-dlls` a `OptiScaler/streamline`
        if catalog.schema_version < 6 {
            if let Ok(bundled) = Self::default_bundled() {
                if let Some(sl) = bundled.get_component("nvidia-streamline").cloned() {
                    if !catalog
                        .components
                        .iter()
                        .any(|c| c.id.eq_ignore_ascii_case("nvidia-streamline"))
                    {
                        catalog.components.push(sl);
                    }
                }
                if let Some(dlss) = catalog
                    .components
                    .iter_mut()
                    .find(|c| c.id.eq_ignore_ascii_case("dlss-runtime-dlls"))
                {
                    dlss.install_subdir = Some("OptiScaler/streamline".to_string());
                }
                for preset in &mut catalog.presets {
                    if preset.id.eq_ignore_ascii_case("full-stack")
                        && !preset
                            .component_ids
                            .iter()
                            .any(|id| id.eq_ignore_ascii_case("nvidia-streamline"))
                    {
                        preset.component_ids.push("nvidia-streamline".to_string());
                    }
                }
                catalog.schema_version = 6;
                migrated = true;
            }
        }

        // Migración automática a schema_version 7: añadir canales seleccionables para OptiScaler
        if catalog.schema_version < 7 {
            if let Ok(bundled) = Self::default_bundled() {
                if let Some(bundled_channels) = bundled
                    .get_component("optiscaler")
                    .and_then(|c| c.github.as_ref())
                    .map(|g| g.channels.clone())
                {
                    if let Some(opti) = catalog
                        .components
                        .iter_mut()
                        .find(|c| c.id.eq_ignore_ascii_case("optiscaler"))
                    {
                        if let Some(gh) = opti.github.as_mut() {
                            if gh.channels.is_empty() {
                                gh.channels = bundled_channels;
                            }
                        }
                    }
                }
                catalog.schema_version = 7;
                migrated = true;
            }
        }

        if migrated {
            let _ = catalog.save_to_path(&user_sources_path).await;
        }
        Ok((catalog, user_sources_path))
    }

    /// Carga el catálogo base (`sources.json`) y combina en memoria los mods personalizados
    /// persistidos en `<config_dir>/custom_mods.json`, sin modificar ni sobrescribir el catálogo base.
    pub async fn load_merged(
        custom_path: Option<PathBuf>,
    ) -> Result<(Self, PathBuf), SourcesError> {
        let (mut catalog, sources_path) = Self::load_or_init(custom_path).await?;
        if let Ok(app_paths) = AppPaths::resolve() {
            if let Ok(custom_mods) = load_custom_mods(&app_paths.custom_mods_file).await {
                catalog.merge_custom_mods(custom_mods);
            }
        }
        Ok((catalog, sources_path))
    }

    /// Combina una lista de mods personalizados del usuario al final del catálogo en memoria,
    /// marcándolos con `user_custom = true` y evitando colisiones con IDs ya existentes.
    pub fn merge_custom_mods(&mut self, custom_mods: Vec<ComponentSource>) {
        let mut seen: HashSet<String> = self
            .components
            .iter()
            .map(|c| c.id.trim().to_ascii_lowercase())
            .collect();
        for mut comp in custom_mods {
            let key = comp.id.trim().to_ascii_lowercase();
            if key.is_empty() || !seen.insert(key) {
                continue;
            }
            comp.user_custom = true;
            self.components.push(comp);
        }
    }

    /// Lee y valida un archivo `sources.json` desde un `&Path`.
    pub async fn load_from_path(path: &Path) -> Result<Self, SourcesError> {
        let raw = tokio::fs::read_to_string(path)
            .await
            .map_err(|source| SourcesError::Io {
                path: path.to_path_buf(),
                source,
            })?;

        let catalog: Self = serde_json::from_str(&raw).map_err(|source| SourcesError::Json {
            path: path.to_path_buf(),
            source,
        })?;

        catalog.validate()?;
        Ok(catalog)
    }

    /// Guarda el catálogo de manera atómica (escribe en temporal `.tmp` y renombra) usando `PathBuf`.
    pub async fn save_to_path(&self, path: &Path) -> Result<(), SourcesError> {
        self.validate()?;

        let target_buf = path.to_path_buf();
        if let Some(parent) = target_buf.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| SourcesError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
        }

        let serialized = serde_json::to_string_pretty(self).map_err(|source| {
            SourcesError::Json {
                path: target_buf.clone(),
                source,
            }
        })?;

        atomic_write_bytes_async(&target_buf, serialized.as_bytes()).await
    }

    /// Obtiene una referencia a un componente por su `id`.
    pub fn get_component(&self, id: &str) -> Option<&ComponentSource> {
        self.components.iter().find(|c| c.id.eq_ignore_ascii_case(id))
    }

    /// Cambia el repositorio activo `"owner/repo"` de un componente (ej. cambiar OptiScaler entre main y un fork)
    /// y registra el fork en `known_forks` si no estaba presente.
    pub fn set_component_repo(
        &mut self,
        component_id: &str,
        new_repo: impl Into<String>,
    ) -> Result<(), SourcesError> {
        let new_repo_trimmed = new_repo.into().trim().to_string();
        validate_owner_repo(&new_repo_trimmed)?;

        let component = self
            .components
            .iter_mut()
            .find(|c| c.id.eq_ignore_ascii_case(component_id))
            .ok_or_else(|| SourcesError::ComponentNotFound(component_id.to_string()))?;

        let github = component.github.as_mut().ok_or_else(|| {
            SourcesError::Validation(format!(
                "El componente '{}' es de importación local y no tiene repositorio GitHub",
                component_id
            ))
        })?;

        github.repo = new_repo_trimmed.clone();
        if !github
            .known_forks
            .iter()
            .any(|f| f.eq_ignore_ascii_case(&new_repo_trimmed))
        {
            github.known_forks.push(new_repo_trimmed);
        }

        Ok(())
    }

    /// Resuelve un preset por su `id` (ej. `"full-stack"`) o por su `name` (ej. `"Full Stack"`),
    /// devolviendo los componentes habilitados que pertenecen al preset en el orden declarado.
    pub fn resolve_preset(&self, preset_id_or_name: &str) -> Result<Vec<&ComponentSource>, SourcesError> {
        let query = preset_id_or_name.trim();
        let preset = self
            .presets
            .iter()
            .find(|p| p.id.eq_ignore_ascii_case(query) || p.name.eq_ignore_ascii_case(query))
            .ok_or_else(|| SourcesError::PresetNotFound(query.to_string()))?;

        let mut resolved = Vec::with_capacity(preset.component_ids.len());
        for comp_id in &preset.component_ids {
            let comp = self
                .get_component(comp_id)
                .ok_or_else(|| SourcesError::ComponentNotFound(comp_id.clone()))?;
            if comp.enabled {
                resolved.push(comp);
            }
        }

        Ok(resolved)
    }

    /// Acceso directo al preset `"Full Stack"`.
    pub fn resolve_full_stack(&self) -> Result<Vec<&ComponentSource>, SourcesError> {
        self.resolve_preset(FULL_STACK_PRESET_ID)
            .or_else(|_| self.resolve_preset(FULL_STACK_PRESET_NAME))
    }

    /// Valida integridad estructural del catálogo: IDs únicos, formato `"owner/repo"` válido,
    /// referencias existentes en presets y presencia del preset `"Full Stack"`.
    pub fn validate(&self) -> Result<(), SourcesError> {
        if self.components.is_empty() {
            return Err(SourcesError::Validation(
                "El catálogo debe definir al menos un componente".to_string(),
            ));
        }

        let mut seen_ids = HashSet::with_capacity(self.components.len());
        for comp in &self.components {
            let normalized_id = comp.id.trim().to_ascii_lowercase();
            if normalized_id.is_empty() {
                return Err(SourcesError::Validation(
                    "Existe un componente con 'id' vacío".to_string(),
                ));
            }
            if !seen_ids.insert(normalized_id) {
                return Err(SourcesError::Validation(format!(
                    "ID de componente duplicado: '{}'",
                    comp.id
                )));
            }

            if let Some(gh) = &comp.github {
                validate_owner_repo(&gh.repo).map_err(|_| {
                    SourcesError::Validation(format!(
                        "El componente '{}' tiene un repositorio GitHub inválido '{}'; se esperaba 'owner/repo'",
                        comp.id, gh.repo
                    ))
                })?;

                for fork in &gh.known_forks {
                    validate_owner_repo(fork).map_err(|_| {
                        SourcesError::Validation(format!(
                            "El componente '{}' incluye un fork inválido '{}'; se esperaba 'owner/repo'",
                            comp.id, fork
                        ))
                    })?;
                }

                for ch in &gh.channels {
                    if ch.id.trim().is_empty() || ch.label.trim().is_empty() {
                        return Err(SourcesError::Validation(format!(
                            "El componente '{}' tiene un canal con 'id' o 'label' vacío",
                            comp.id
                        )));
                    }
                    validate_owner_repo(&ch.repo).map_err(|_| {
                        SourcesError::Validation(format!(
                            "El componente '{}' incluye un canal '{}' con repo inválido '{}'; se esperaba 'owner/repo'",
                            comp.id, ch.id, ch.repo
                        ))
                    })?;
                }
            } else if comp.source_type == SourceType::GitHub {
                return Err(SourcesError::Validation(format!(
                    "El componente '{}' declara source_type 'github' pero no define el bloque 'github'",
                    comp.id
                )));
            }
        }

        let mut has_full_stack = false;
        for preset in &self.presets {
            if preset.id.eq_ignore_ascii_case(FULL_STACK_PRESET_ID)
                || preset.name.eq_ignore_ascii_case(FULL_STACK_PRESET_NAME)
            {
                has_full_stack = true;
            }

            for comp_id in &preset.component_ids {
                if !seen_ids.contains(&comp_id.trim().to_ascii_lowercase()) {
                    return Err(SourcesError::Validation(format!(
                        "El preset '{}' referencia un componente inexistente: '{}'",
                        preset.name, comp_id
                    )));
                }
            }
        }

        if !has_full_stack {
            return Err(SourcesError::Validation(
                "El catálogo debe contener el preset 'Full Stack' (id 'full-stack' o nombre 'Full Stack')"
                    .to_string(),
            ));
        }

        Ok(())
    }
}

/// Verifica que un identificador de repositorio siga estrictamente `"owner/repo"`.
pub fn validate_owner_repo(repo: &str) -> Result<(&str, &str), SourcesError> {
    let trimmed = repo.trim();
    let mut parts = trimmed.split('/');
    let owner = parts.next().unwrap_or_default().trim();
    let name = parts.next().unwrap_or_default().trim();

    if owner.is_empty() || name.is_empty() || parts.next().is_some() {
        return Err(SourcesError::Validation(format!(
            "Repositorio '{}' inválido; debe tener formato 'owner/repo'",
            repo
        )));
    }

    let valid_chars = |s: &str| {
        s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };

    if !valid_chars(owner) || !valid_chars(name) {
        return Err(SourcesError::Validation(format!(
            "Repositorio '{}' contiene caracteres no permitidos",
            repo
        )));
    }

    Ok((owner, name))
}

/// Normaliza una entrada de repositorio de GitHub (`"owner/repo"` o URL completa
/// `"https://github.com/owner/repo"`, con o sin `/` final o `.git`) y valida su formato estricto.
pub fn normalize_github_repo(input: &str) -> Result<String, SourcesError> {
    let mut s = input.trim();
    if s.is_empty() {
        return Err(SourcesError::Validation(
            "El repositorio de GitHub no puede estar vacío (usa 'owner/repo' o URL completa)"
                .to_string(),
        ));
    }

    // Quitar esquema http:// o https:// (case-insensitive)
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("https://") {
        s = &s[8..];
    } else if lower.starts_with("http://") {
        s = &s[7..];
    }

    // Quitar prefijo www. si existe
    if s.to_ascii_lowercase().starts_with("www.") {
        s = &s[4..];
    }

    // Quitar dominio github.com/ si existe
    if s.to_ascii_lowercase().starts_with("github.com/") {
        s = &s["github.com/".len()..];
    }

    // Quitar query string o fragmento (#...)
    if let Some((before, _)) = s.split_once('?') {
        s = before;
    }
    if let Some((before, _)) = s.split_once('#') {
        s = before;
    }

    // Quitar barras iniciales/finales
    s = s.trim_matches('/');

    // Quitar sufijo .git si existe
    if s.len() > 4 && s[s.len() - 4..].eq_ignore_ascii_case(".git") {
        s = &s[..s.len() - 4];
    }

    let (owner, name) = validate_owner_repo(s)?;
    Ok(format!("{owner}/{name}"))
}

/// Genera un ID seguro en formato slug a partir del nombre visible de un mod personalizado.
pub fn slugify_custom_mod_id(name: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if (ch == '-' || ch == '_' || ch.is_whitespace()) && !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    slug.trim_matches('-').to_string()
}

/// Construye un `AssetFilter` a partir del patrón opcional ingresado por el usuario.
/// Si está vacío, detecta automáticamente el primer `.zip`, `.7z` o `.dll` (y `.asi`).
pub fn build_asset_filter_from_pattern(pattern: Option<&str>) -> AssetFilter {
    let default_excludes = vec![
        "pdb".to_string(),
        "symbols".to_string(),
        "source".to_string(),
        "sha256".to_string(),
    ];
    let default_exts = vec![
        ".zip".to_string(),
        ".7z".to_string(),
        ".dll".to_string(),
        ".asi".to_string(),
    ];

    let raw = pattern.map(str::trim).unwrap_or("");
    if raw.is_empty() {
        return AssetFilter {
            preferred_extensions: default_exts,
            name_contains: Vec::new(),
            exclude_contains: default_excludes,
        };
    }

    let cleaned = raw.trim_start_matches('*');
    if !cleaned.contains('*')
        && cleaned.starts_with('.')
        && !cleaned[1..].contains('.')
        && !cleaned.contains('/')
    {
        return AssetFilter {
            preferred_extensions: vec![cleaned.to_ascii_lowercase()],
            name_contains: Vec::new(),
            exclude_contains: default_excludes,
        };
    }

    let segments: Vec<String> = raw
        .split('*')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect();

    if segments.is_empty() {
        return AssetFilter {
            preferred_extensions: default_exts,
            name_contains: Vec::new(),
            exclude_contains: default_excludes,
        };
    }

    let lower = raw.to_ascii_lowercase();
    let preferred_extensions = [".zip", ".7z", ".dll", ".asi"]
        .iter()
        .find(|ext| lower.ends_with(**ext))
        .map(|ext| vec![(*ext).to_string()])
        .unwrap_or(default_exts);

    AssetFilter {
        preferred_extensions,
        name_contains: segments,
        exclude_contains: default_excludes,
    }
}

/// Normaliza y valida la carpeta destino relativa en el juego para un mod personalizado.
pub fn normalize_custom_install_subdir(subdir: &str) -> Result<String, SourcesError> {
    let normalized = subdir.trim().replace('\\', "/");
    let trimmed = normalized.trim_matches('/');
    if trimmed.is_empty() {
        return Err(SourcesError::Validation(
            "La carpeta de destino en el juego no puede estar vacía".to_string(),
        ));
    }
    if !trimmed.to_ascii_lowercase().starts_with("optiscaler/") {
        return Err(SourcesError::Validation(
            "La carpeta de destino debe estar bajo 'OptiScaler/'".to_string(),
        ));
    }
    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(SourcesError::Validation(format!(
                "Carpeta de destino inválida: '{subdir}'"
            )));
        }
    }
    Ok(trimmed.to_string())
}

/// Valida `CustomModInput` contra los componentes existentes (catálogo base + mods custom)
/// y construye el `ComponentSource` listo para persistirse en `custom_mods.json`.
pub fn build_custom_mod_component(
    input: &CustomModInput,
    existing_components: &[ComponentSource],
) -> Result<ComponentSource, SourcesError> {
    let display_name = input.name.trim();
    if display_name.is_empty() {
        return Err(SourcesError::Validation(
            "El nombre para mostrar es obligatorio".to_string(),
        ));
    }

    let id = slugify_custom_mod_id(display_name);
    if id.is_empty() {
        return Err(SourcesError::Validation(
            "El nombre debe contener al menos una letra o número".to_string(),
        ));
    }

    if existing_components
        .iter()
        .any(|c| c.id.eq_ignore_ascii_case(&id) || c.name.trim().eq_ignore_ascii_case(display_name))
    {
        return Err(SourcesError::Validation(format!(
            "Ya existe un mod con el nombre o ID '{display_name}' ('{id}')"
        )));
    }

    let repo = normalize_github_repo(&input.repo)?;
    let install_subdir = normalize_custom_install_subdir(&input.install_subdir)?;
    let asset_filter = build_asset_filter_from_pattern(input.asset_pattern.as_deref());

    let description = input
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("Custom GitHub mod ({repo})"));

    let category = if install_subdir.to_ascii_lowercase().ends_with("/dlssg") {
        ComponentCategory::FrameGeneration
    } else {
        ComponentCategory::DlssAndMods
    };

    Ok(ComponentSource {
        id,
        name: display_name.to_string(),
        category,
        description,
        enabled: true,
        source_type: SourceType::GitHub,
        install_subdir: Some(install_subdir),
        github: Some(GitHubSourceConfig {
            repo: repo.clone(),
            known_forks: vec![repo],
            channels: Vec::new(),
            tag_pin: None,
            include_prereleases: true,
            asset_filter,
        }),
        local_import: None,
        expected_files: Vec::new(),
        user_custom: true,
    })
}

/// Resumen del resultado de importar/fusionar un archivo `custom_mods.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomModsImportSummary {
    pub imported: usize,
    pub skipped_duplicates: usize,
    pub skipped_invalid: usize,
    pub total_custom_mods: usize,
}

/// Fusiona mods personalizados importados en `existing_custom` sin tocar `sources.json`
/// y evitando duplicados de ID o repositorio GitHub contra el catálogo base y los mods ya registrados.
pub fn merge_imported_custom_mods(
    base_components: &[ComponentSource],
    existing_custom: &mut Vec<ComponentSource>,
    incoming: Vec<ComponentSource>,
) -> CustomModsImportSummary {
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut seen_repos: HashSet<String> = HashSet::new();

    for comp in base_components.iter().chain(existing_custom.iter()) {
        let id = comp.id.trim().to_ascii_lowercase();
        if !id.is_empty() {
            seen_ids.insert(id);
        }
        if let Some(gh) = &comp.github {
            let mut index_repo = |raw_repo: &str| {
                if let Ok(norm) = normalize_github_repo(raw_repo) {
                    seen_repos.insert(norm.to_ascii_lowercase());
                } else {
                    let raw = raw_repo.trim().to_ascii_lowercase();
                    if !raw.is_empty() {
                        seen_repos.insert(raw);
                    }
                }
            };
            index_repo(&gh.repo);
            for fork in &gh.known_forks {
                index_repo(fork);
            }
            for channel in &gh.channels {
                index_repo(&channel.repo);
            }
        }
    }

    let mut imported = 0usize;
    let mut skipped_duplicates = 0usize;
    let mut skipped_invalid = 0usize;

    for mut comp in incoming {
        let display_name = comp.name.trim().to_string();
        if display_name.is_empty() {
            skipped_invalid += 1;
            continue;
        }

        let id = if comp.id.trim().is_empty() {
            slugify_custom_mod_id(&display_name)
        } else {
            slugify_custom_mod_id(&comp.id)
        };
        if id.is_empty() {
            skipped_invalid += 1;
            continue;
        }

        let Some(mut gh) = comp.github.take() else {
            skipped_invalid += 1;
            continue;
        };
        let Ok(norm_repo) = normalize_github_repo(&gh.repo) else {
            skipped_invalid += 1;
            continue;
        };

        let install_subdir = match comp.install_subdir.as_deref() {
            Some(sub) if !sub.trim().is_empty() => match normalize_custom_install_subdir(sub) {
                Ok(valid) => Some(valid),
                Err(_) => {
                    skipped_invalid += 1;
                    continue;
                }
            },
            _ => None,
        };

        let id_key = id.to_ascii_lowercase();
        let repo_key = norm_repo.to_ascii_lowercase();
        if seen_ids.contains(&id_key) || seen_repos.contains(&repo_key) {
            skipped_duplicates += 1;
            continue;
        }

        gh.repo = norm_repo.clone();
        if !gh
            .known_forks
            .iter()
            .any(|f| f.eq_ignore_ascii_case(&norm_repo))
        {
            gh.known_forks.insert(0, norm_repo);
        }

        comp.id = id;
        comp.name = display_name;
        comp.source_type = SourceType::GitHub;
        comp.install_subdir = install_subdir;
        comp.github = Some(gh);
        comp.user_custom = true;

        seen_ids.insert(id_key);
        seen_repos.insert(repo_key);
        existing_custom.push(comp);
        imported += 1;
    }

    CustomModsImportSummary {
        imported,
        skipped_duplicates,
        skipped_invalid,
        total_custom_mods: existing_custom.len(),
    }
}

/// Carga la lista de mods personalizados del usuario desde `<config_dir>/custom_mods.json`.
/// Si el archivo aún no existe, devuelve una lista vacía sin error.
pub async fn load_custom_mods(path: &Path) -> Result<Vec<ComponentSource>, SourcesError> {
    if !tokio::fs::try_exists(path).await.unwrap_or(false) {
        return Ok(Vec::new());
    }

    let raw = tokio::fs::read_to_string(path)
        .await
        .map_err(|source| SourcesError::Io {
            path: path.to_path_buf(),
            source,
        })?;

    let mut mods: Vec<ComponentSource> =
        serde_json::from_str(&raw).map_err(|source| SourcesError::Json {
            path: path.to_path_buf(),
            source,
        })?;

    for m in &mut mods {
        m.user_custom = true;
    }

    Ok(mods)
}

/// Persiste la lista de mods personalizados del usuario de forma atómica en `custom_mods.json`.
pub async fn save_custom_mods(path: &Path, mods: &[ComponentSource]) -> Result<(), SourcesError> {
    let target_buf = path.to_path_buf();
    if let Some(parent) = target_buf.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|source| SourcesError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
    }

    let serialized = serde_json::to_string_pretty(mods).map_err(|source| SourcesError::Json {
        path: target_buf.clone(),
        source,
    })?;

    atomic_write_bytes_async(&target_buf, serialized.as_bytes()).await
}

async fn atomic_write_bytes_async(target: &Path, bytes: &[u8]) -> Result<(), SourcesError> {
    use tokio::io::AsyncWriteExt;

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let file_name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file.json".to_string());
    let tmp_path =
        target.with_file_name(format!(".{file_name}.{}.{}.tmp", std::process::id(), nanos));

    let write_res = async {
        let mut file = tokio::fs::File::create(&tmp_path).await?;
        file.write_all(bytes).await?;
        file.sync_all().await?;
        Ok::<(), std::io::Error>(())
    }
    .await;

    if let Err(source) = write_res {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(SourcesError::Io {
            path: tmp_path,
            source,
        });
    }

    if let Err(source) = tokio::fs::rename(&tmp_path, target).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(SourcesError::Io {
            path: target.to_path_buf(),
            source,
        });
    }

    Ok(())
}

/// Detecta si hay un `sources.json` editable junto al ejecutable o en la raíz del workspace durante desarrollo.
async fn detect_local_editable_sources() -> Option<PathBuf> {
    // Solo junto al ejecutable (nunca el directorio de trabajo, que puede ser cualquier carpeta).
    let candidate = std::env::current_exe().ok()?.parent()?.join("sources.json");
    if tokio::fs::try_exists(&candidate).await.unwrap_or(false) {
        Some(candidate)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_sources_json_is_valid_and_resolves_full_stack() {
        let mut catalog = SourcesCatalog::default_bundled().expect("bundled sources.json must parse");
        let full_stack = catalog
            .resolve_full_stack()
            .expect("Full Stack preset must resolve");
        assert!(full_stack.len() >= 4);

        catalog
            .set_component_repo("optiscaler", "cdozdil/OptiScaler")
            .expect("switching OptiScaler fork must succeed");
        assert_eq!(
            catalog
                .get_component("optiscaler")
                .unwrap()
                .github
                .as_ref()
                .unwrap()
                .repo,
            "cdozdil/OptiScaler"
        );
    }

    #[test]
    fn optiscaler_channels_resolve_effective_github_config() {
        let catalog = SourcesCatalog::default_bundled().expect("bundled sources.json must parse");
        let opti = catalog.get_component("optiscaler").unwrap();
        let channels = &opti.github.as_ref().unwrap().channels;
        assert!(channels.iter().any(|c| c.id == "official-nightly"));
        assert!(channels.iter().any(|c| c.id == "official-stable"));

        let nightly = opti.effective_github(Some("official-nightly")).unwrap();
        assert_eq!(nightly.repo, "optiscaler/OptiScaler-nightly");
        assert!(nightly.include_prereleases);

        let stable = opti.effective_github(Some("official-stable")).unwrap();
        assert_eq!(stable.repo, "optiscaler/OptiScaler");
        assert!(!stable.include_prereleases);

        let fallback = opti.effective_github(Some("non-existent")).unwrap();
        assert_eq!(fallback.repo, "optiscaler/OptiScaler-nightly");
    }

    #[test]
    fn normalizes_and_validates_github_owner_repo() {
        assert_eq!(
            normalize_github_repo("owner/repo").unwrap(),
            "owner/repo"
        );
        assert_eq!(
            normalize_github_repo("  https://github.com/FakeMichau/dlssg-to-xefg/  ").unwrap(),
            "FakeMichau/dlssg-to-xefg"
        );
        assert_eq!(
            normalize_github_repo("http://www.github.com/User_1/My-Mod.v2.git").unwrap(),
            "User_1/My-Mod.v2"
        );
        assert_eq!(
            normalize_github_repo("github.com/optiscaler/OptiScaler").unwrap(),
            "optiscaler/OptiScaler"
        );

        assert!(normalize_github_repo("").is_err());
        assert!(normalize_github_repo("just-owner").is_err());
        assert!(normalize_github_repo("https://github.com/owner/repo/releases").is_err());
        assert!(normalize_github_repo("owner/bad repo").is_err());
    }

    #[tokio::test]
    async fn custom_mods_validation_persistence_and_merge() {
        let mut catalog = SourcesCatalog::default_bundled().expect("bundled catalog");
        let base_len = catalog.components.len();

        // Duplicate name or ID against base catalog must fail
        let dup_input = CustomModInput {
            name: "DittoSR".to_string(),
            repo: "https://github.com/example/dittosr".to_string(),
            install_subdir: "OptiScaler/custom/DittoSR/".to_string(),
            asset_pattern: None,
            description: None,
        };
        assert!(build_custom_mod_component(&dup_input, &catalog.components).is_err());

        // Valid custom mod with full GitHub URL and extension filter
        let valid_input = CustomModInput {
            name: "MiNuevoFG".to_string(),
            repo: "https://github.com/devuser/MiNuevoFG.git".to_string(),
            install_subdir: "OptiScaler/custom/MiNuevoFG/dlssg/".to_string(),
            asset_pattern: Some(".zip".to_string()),
            description: Some("Frame gen custom de prueba".to_string()),
        };
        let comp = build_custom_mod_component(&valid_input, &catalog.components)
            .expect("valid custom mod must build");
        assert_eq!(comp.id, "minuevofg");
        assert!(comp.user_custom);
        assert_eq!(comp.category, ComponentCategory::FrameGeneration);
        assert_eq!(
            comp.install_subdir.as_deref(),
            Some("OptiScaler/custom/MiNuevoFG/dlssg")
        );
        let gh = comp.github.as_ref().unwrap();
        assert_eq!(gh.repo, "devuser/MiNuevoFG");
        assert_eq!(gh.asset_filter.preferred_extensions, vec![".zip"]);

        // Persist to a temporary custom_mods.json and reload
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let tmp_dir = std::env::temp_dir().join(format!("optideck_custom_mods_test_{nanos}"));
        let json_path = tmp_dir.join("custom_mods.json");

        save_custom_mods(&json_path, &[comp.clone()])
            .await
            .expect("save_custom_mods must succeed");
        let loaded = load_custom_mods(&json_path)
            .await
            .expect("load_custom_mods must succeed");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "minuevofg");
        assert!(loaded[0].user_custom);

        // Merge with base catalog
        catalog.merge_custom_mods(loaded);
        assert_eq!(catalog.components.len(), base_len + 1);
        let merged = catalog.get_component("minuevofg").expect("merged mod present");
        assert!(merged.user_custom);
        assert!(!catalog.get_component("optiscaler").unwrap().user_custom);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn merge_imported_custom_mods_deduplicates_ids_and_repos_without_touching_base() {
        let base_catalog = SourcesCatalog::default_bundled().expect("bundled catalog");
        let base_count = base_catalog.components.len();

        let existing_mod = build_custom_mod_component(
            &CustomModInput {
                name: "ExistingCustom".to_string(),
                repo: "alice/existing-mod".to_string(),
                install_subdir: "OptiScaler/custom/ExistingCustom/".to_string(),
                asset_pattern: None,
                description: None,
            },
            &base_catalog.components,
        )
        .unwrap();
        let mut custom_mods = vec![existing_mod];

        let valid_new = build_custom_mod_component(
            &CustomModInput {
                name: "BrandNewMod".to_string(),
                repo: "https://github.com/bob/brand-new-mod.git".to_string(),
                install_subdir: "OptiScaler/custom/BrandNewMod/".to_string(),
                asset_pattern: Some(".zip".to_string()),
                description: Some("Imported mod".to_string()),
            },
            &base_catalog.components,
        )
        .unwrap();

        // Duplicate repo against base catalog (Vancete/DittoSR) even with different ID/name
        let dup_base_repo = ComponentSource {
            id: "ditto-clone".to_string(),
            name: "Ditto Clone".to_string(),
            category: ComponentCategory::DlssAndMods,
            description: "dup".to_string(),
            enabled: true,
            source_type: SourceType::GitHub,
            install_subdir: Some("OptiScaler/custom/DittoClone".to_string()),
            github: Some(GitHubSourceConfig {
                repo: "https://github.com/vancete/dittosr".to_string(),
                known_forks: vec![],
                channels: vec![],
                tag_pin: None,
                include_prereleases: true,
                asset_filter: AssetFilter::default(),
            }),
            local_import: None,
            expected_files: vec![],
            user_custom: true,
        };

        // Duplicate ID against existing_custom
        let dup_custom_id = ComponentSource {
            id: "existingcustom".to_string(),
            name: "Existing Custom 2".to_string(),
            category: ComponentCategory::DlssAndMods,
            description: "dup".to_string(),
            enabled: true,
            source_type: SourceType::GitHub,
            install_subdir: Some("OptiScaler/custom/ExistingCustom2".to_string()),
            github: Some(GitHubSourceConfig {
                repo: "carol/other-repo".to_string(),
                known_forks: vec![],
                channels: vec![],
                tag_pin: None,
                include_prereleases: true,
                asset_filter: AssetFilter::default(),
            }),
            local_import: None,
            expected_files: vec![],
            user_custom: true,
        };

        // Invalid entry (bad repo)
        let invalid_entry = ComponentSource {
            id: "broken-mod".to_string(),
            name: "Broken".to_string(),
            category: ComponentCategory::DlssAndMods,
            description: "bad".to_string(),
            enabled: true,
            source_type: SourceType::GitHub,
            install_subdir: Some("OptiScaler/custom/Broken".to_string()),
            github: Some(GitHubSourceConfig {
                repo: "not-a-valid-repo".to_string(),
                known_forks: vec![],
                channels: vec![],
                tag_pin: None,
                include_prereleases: true,
                asset_filter: AssetFilter::default(),
            }),
            local_import: None,
            expected_files: vec![],
            user_custom: true,
        };

        let summary = merge_imported_custom_mods(
            &base_catalog.components,
            &mut custom_mods,
            vec![valid_new, dup_base_repo, dup_custom_id, invalid_entry],
        );

        assert_eq!(summary.imported, 1);
        assert_eq!(summary.skipped_duplicates, 2);
        assert_eq!(summary.skipped_invalid, 1);
        assert_eq!(summary.total_custom_mods, 2);
        assert_eq!(base_catalog.components.len(), base_count);
        assert!(custom_mods.iter().any(|m| m.id == "brandnewmod"));
    }
}
