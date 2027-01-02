use crate::core::paths::{sanitize_path_segment, AppPaths, PathError};
use crate::core::sources::{AssetFilter, ComponentSource, SourcesCatalog, SourcesError};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_ENCODING, AUTHORIZATION, USER_AGENT};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use walkdir::WalkDir;

const GITHUB_API_BASE: &str = "https://api.github.com";
const APP_USER_AGENT: &str = concat!(
    "OptiDeck/",
    env!("CARGO_PKG_VERSION"),
    " (Tauri v2; Windows/Linux)"
);
const MANIFEST_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum DownloadError {
    #[error(transparent)]
    Path(#[from] PathError),

    #[error(transparent)]
    Sources(#[from] SourcesError),

    #[error("Error de red consultando GitHub ({context}): {source}")]
    Http {
        context: String,
        #[source]
        source: reqwest::Error,
    },

    #[error("GitHub API devolvió HTTP {status} para '{repo}': {message}")]
    GitHubApi {
        repo: String,
        status: u16,
        message: String,
    },

    #[error("Límite de consultas de GitHub alcanzado (60/h). Espera ~{reset_minutes} min o añade un GitHub Token.")]
    RateLimited { reset_minutes: u64 },

    #[error("No se encontró ninguna release publicada para el repositorio '{repo}'")]
    NoReleaseFound { repo: String },

    #[error("La release '{tag}' de '{repo}' no contiene ningún asset compatible con el filtro configurado")]
    NoMatchingAsset { repo: String, tag: String },

    #[error("Error de E/S en '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Error serializando manifiesto de caché en '{path}': {source}")]
    ManifestJson {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("Timeout leyendo datos de '{asset}' (30s sin recibir datos)")]
    StreamTimeout { asset: String },

    #[error("Fallo de integridad en '{asset}': esperado {expected}, obtenido {actual}")]
    IntegrityMismatch {
        asset: String,
        expected: String,
        actual: String,
    },
}

/// Modelo parcial de un Release en la API REST v3 de GitHub.
#[derive(Debug, Clone, Deserialize)]
pub struct GitHubRelease {
    pub tag_name: String,
    pub name: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    pub published_at: Option<String>,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<GitHubAsset>,
}

/// Modelo parcial de un Asset descargable en GitHub Releases.
#[derive(Debug, Clone, Deserialize)]
pub struct GitHubAsset {
    pub id: u64,
    pub name: String,
    pub size: u64,
    pub browser_download_url: String,
    pub content_type: Option<String>,
    /// Campo opcional provisto por GitHub con formato `"sha256:<hex>"`.
    pub digest: Option<String>,
}

/// Entrada persistida en `cache_manifest.json` para recordar versión/tag, hash y `PathBuf` local.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedPackageEntry {
    pub component_id: String,
    pub repo: String,
    pub tag_name: String,
    pub release_name: Option<String>,
    pub prerelease: bool,
    pub asset_id: u64,
    pub asset_name: String,
    pub local_path: PathBuf,
    pub size_bytes: u64,
    pub sha256: String,
    pub cached_at_unix_secs: u64,
}

/// Manifiesto persistente almacenado en el directorio de caché del usuario.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheManifest {
    pub schema_version: u32,
    pub entries: BTreeMap<String, CachedPackageEntry>,
}

impl Default for CacheManifest {
    fn default() -> Self {
        Self {
            schema_version: MANIFEST_SCHEMA_VERSION,
            entries: BTreeMap::new(),
        }
    }
}

fn cache_manifest_mutex() -> &'static tokio::sync::Mutex<()> {
    static LOCK: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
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

fn dir_or_file_size(path: &Path) -> u64 {
    if path.is_file() {
        std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
    } else if path.is_dir() {
        WalkDir::new(path)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
            .filter_map(|e| e.metadata().ok())
            .map(|m| m.len())
            .sum()
    } else {
        0
    }
}

fn percent_encode_path_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.as_bytes() {
        let is_unreserved = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(*byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(&mut out, "%{byte:02X}");
        }
    }
    out
}

impl CacheManifest {
    /// Carga el manifiesto desde un `&Path` o devuelve uno vacío si aún no existe.
    pub async fn load_or_default(manifest_path: &Path) -> Result<Self, DownloadError> {
        let exists =
            tokio::fs::try_exists(manifest_path)
                .await
                .map_err(|source| DownloadError::Io {
                    path: manifest_path.to_path_buf(),
                    source,
                })?;
        if !exists {
            return Ok(Self::default());
        }

        let raw = tokio::fs::read_to_string(manifest_path)
            .await
            .map_err(|source| DownloadError::Io {
                path: manifest_path.to_path_buf(),
                source,
            })?;

        serde_json::from_str(&raw).map_err(|source| DownloadError::ManifestJson {
            path: manifest_path.to_path_buf(),
            source,
        })
    }

    /// Persiste el manifiesto de caché de forma atómica usando `PathBuf`.
    pub async fn save(&self, manifest_path: &Path) -> Result<(), DownloadError> {
        let target = manifest_path.to_path_buf();
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| DownloadError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
        }

        let serialized =
            serde_json::to_string_pretty(self).map_err(|source| DownloadError::ManifestJson {
                path: target.clone(),
                source,
            })?;

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let file_name = target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "cache_manifest.json".to_string());
        let tmp_path =
            target.with_file_name(format!(".{file_name}.{}.{}.tmp", std::process::id(), nanos));

        let write_res = async {
            let mut file = tokio::fs::File::create(&tmp_path).await?;
            file.write_all(serialized.as_bytes()).await?;
            file.sync_all().await?;
            Ok::<(), std::io::Error>(())
        }
        .await;

        if let Err(source) = write_res {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(DownloadError::Io {
                path: tmp_path,
                source,
            });
        }

        if let Err(source) = tokio::fs::rename(&tmp_path, &target).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(DownloadError::Io {
                path: target,
                source,
            });
        }

        Ok(())
    }
}

/// Estado resultante al sincronizar un componente con GitHub Releases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncStatus {
    /// El paquete fue descargado y almacenado en la caché local.
    Downloaded,
    /// El tag/versión en caché ya coincide con GitHub y el archivo local es íntegro; se omitió la descarga.
    SkippedUpToDate,
}

/// Resultado detallado de la operación de sincronización/descarga de un componente.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadOutcome {
    pub component_id: String,
    pub component_name: String,
    pub repo: String,
    pub tag_name: String,
    pub asset_name: String,
    pub local_path: PathBuf,
    pub size_bytes: u64,
    pub sha256: String,
    pub status: SyncStatus,
}

/// Resumen offline del estado en caché de un componente del catálogo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentCacheState {
    pub component_id: String,
    pub configured_repo: String,
    pub cached_tag: Option<String>,
    pub cached_asset: Option<String>,
    pub local_path: Option<PathBuf>,
    pub is_file_present: bool,
    pub repo_matches_cache: bool,
    pub size_bytes: Option<u64>,
}

/// Estadísticas globales del directorio de caché persistente calculadas con `WalkDir` y `PathBuf`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheOverview {
    pub cache_root: PathBuf,
    pub manifest_path: PathBuf,
    pub total_files: usize,
    pub total_bytes: u64,
    pub components: Vec<ComponentCacheState>,
}

/// Resultado de limpiar archivos temporales y versiones antiguas de la caché local.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheCleanupSummary {
    pub removed_files: usize,
    pub removed_dirs: usize,
    pub freed_bytes: u64,
}

/// Gestor asíncrono de descargas desde GitHub Releases con caché local persistente.
#[derive(Debug, Clone)]
pub struct PackageDownloader {
    client: reqwest::Client,
    paths: AppPaths,
    optiscaler_channel: Option<String>,
}

impl PackageDownloader {
    /// Inicializa el descargador resolviendo las rutas persistentes del sistema (`directories`).
    /// Usa el `github_token` recibido, o el guardado en `settings.json`, o la variable `GITHUB_TOKEN`.
    pub fn new(github_token: Option<String>) -> Result<Self, DownloadError> {
        let paths = AppPaths::resolve()?;
        let settings = AppPaths::load_settings();
        let effective_token = github_token.or(settings.github_token);
        let mut downloader = Self::with_paths(paths, effective_token)?;
        downloader.optiscaler_channel = settings.optiscaler_channel;
        Ok(downloader)
    }

    /// Inicializa el descargador con un `AppPaths` explícito (todo basado en `PathBuf`).
    pub fn with_paths(
        paths: AppPaths,
        github_token: Option<String>,
    ) -> Result<Self, DownloadError> {
        let token = github_token.or_else(|| {
            std::env::var("GITHUB_TOKEN")
                .ok()
                .filter(|t| !t.trim().is_empty())
        });

        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(APP_USER_AGENT));
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.github+json"),
        );
        headers.insert(
            "X-GitHub-Api-Version",
            HeaderValue::from_static("2022-11-28"),
        );

        if let Some(tok) = token {
            if let Ok(auth_val) = HeaderValue::from_str(&format!("Bearer {}", tok.trim())) {
                headers.insert(AUTHORIZATION, auth_val);
            }
        }

        let client = reqwest::Client::builder()
            .default_headers(headers)
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|source| DownloadError::Http {
                context: "inicializando cliente HTTP".to_string(),
                source,
            })?;

        Ok(Self {
            client,
            paths,
            optiscaler_channel: None,
        })
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn effective_github(
        &self,
        component: &ComponentSource,
    ) -> Option<crate::core::sources::GitHubSourceConfig> {
        component.effective_github(self.optiscaler_channel.as_deref())
    }

    /// Consulta la API de GitHub Releases para determinar la release objetivo de un componente.
    pub async fn fetch_target_release(
        &self,
        component: &ComponentSource,
    ) -> Result<GitHubRelease, DownloadError> {
        let gh = self.effective_github(component).ok_or_else(|| {
            DownloadError::NoReleaseFound {
                repo: format!("local:{}", component.id),
            }
        })?;
        let (owner, repo_name) = gh.split_owner_repo()?;
        let repo_slug = format!("{owner}/{repo_name}");

        // 1. Si el usuario fijó un tag específico en sources.json
        if let Some(pinned_tag) = gh
            .tag_pin
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            let encoded_tag = percent_encode_path_segment(pinned_tag);
            let url =
                format!("{GITHUB_API_BASE}/repos/{owner}/{repo_name}/releases/tags/{encoded_tag}");
            return self.get_release_json(&url, &repo_slug).await;
        }

        // 2. Si solo se desean releases estables, intentamos primero `/releases/latest`
        if !gh.include_prereleases {
            let latest_url = format!("{GITHUB_API_BASE}/repos/{owner}/{repo_name}/releases/latest");
            let response = self
                .client
                .get(&latest_url)
                .send()
                .await
                .map_err(|source| DownloadError::Http {
                    context: latest_url.clone(),
                    source,
                })?;

            if response.status().is_success() {
                return response
                    .json::<GitHubRelease>()
                    .await
                    .map_err(|source| DownloadError::Http {
                        context: format!("parseando JSON de {latest_url}"),
                        source,
                    });
            }

            // Si devuelve 404 (p. ej. el repo solo publica pre-releases), caemos al listado general
            if response.status() != StatusCode::NOT_FOUND {
                let status = response.status();
                let headers = response.headers().clone();
                let body = response.text().await.unwrap_or_default();
                if let Some(mins) = detect_rate_limit(status, &headers, &body) {
                    return Err(DownloadError::RateLimited {
                        reset_minutes: mins,
                    });
                }
                return Err(DownloadError::GitHubApi {
                    repo: repo_slug,
                    status: status.as_u16(),
                    message: summarize_api_error(&body),
                });
            }
        }

        // 3. Listado paginado de releases (necesario cuando `include_prereleases == true` o como fallback)
        const PER_PAGE: usize = 30;
        const MAX_PAGES: usize = 5;
        let mut fallback_with_asset: Option<GitHubRelease> = None;
        let mut fallback_any_non_draft: Option<GitHubRelease> = None;

        for page in 1..=MAX_PAGES {
            let list_url = format!(
                "{GITHUB_API_BASE}/repos/{owner}/{repo_name}/releases?per_page={PER_PAGE}&page={page}"
            );
            let releases: Vec<GitHubRelease> = self
                .send_checked(&list_url, &repo_slug)
                .await?
                .json()
                .await
                .map_err(|source| DownloadError::Http {
                    context: format!("parseando lista de releases de {repo_slug} (página {page})"),
                    source,
                })?;

            let page_len = releases.len();
            for rel in releases {
                if rel.draft {
                    continue;
                }
                let has_matching_asset = select_best_asset(&rel.assets, &gh.asset_filter).is_some();
                if (gh.include_prereleases || !rel.prerelease) && has_matching_asset {
                    return Ok(rel);
                }
                if has_matching_asset && fallback_with_asset.is_none() {
                    fallback_with_asset = Some(rel.clone());
                }
                if fallback_any_non_draft.is_none() {
                    fallback_any_non_draft = Some(rel);
                }
            }

            if page_len < PER_PAGE {
                break;
            }
        }

        fallback_with_asset
            .or(fallback_any_non_draft)
            .ok_or(DownloadError::NoReleaseFound { repo: repo_slug })
    }

    /// Descarga un componente a la caché persistente o lo omite si la versión/tag en caché ya está al día.
    pub async fn sync_component(
        &self,
        component: &ComponentSource,
        force_redownload: bool,
    ) -> Result<DownloadOutcome, DownloadError> {
        self.sync_component_with_progress(component, force_redownload, &|_, _| {})
            .await
    }

    /// Igual que `sync_component`, invocando `on_progress(downloaded_bytes, total_bytes)` cada ~500 ms.
    pub async fn sync_component_with_progress(
        &self,
        component: &ComponentSource,
        force_redownload: bool,
        on_progress: &(dyn Fn(u64, u64) + Send + Sync),
    ) -> Result<DownloadOutcome, DownloadError> {
        let gh = self.effective_github(component).ok_or_else(|| {
            DownloadError::NoReleaseFound {
                repo: format!("local:{}", component.id),
            }
        })?;
        self.paths.ensure_dirs().await?;

        let release = self.fetch_target_release(component).await?;
        let asset = select_best_asset(&release.assets, &gh.asset_filter).ok_or_else(|| {
            DownloadError::NoMatchingAsset {
                repo: gh.repo.clone(),
                tag: release.tag_name.clone(),
            }
        })?;

        // Comprobar si la caché ya tiene exactamente este repositorio, tag y asset íntegro en disco
        if !force_redownload {
            let _guard = cache_manifest_mutex().lock().await;
            let manifest =
                CacheManifest::load_or_default(&self.paths.cache_manifest_file).await?;
            if let Some(existing) = manifest.entries.get(&component.id) {
                if Box::pin(is_cache_entry_up_to_date(existing, &gh.repo, &release, asset)).await {
                    return Ok(DownloadOutcome {
                        component_id: component.id.clone(),
                        component_name: component.name.clone(),
                        repo: gh.repo.clone(),
                        tag_name: existing.tag_name.clone(),
                        asset_name: existing.asset_name.clone(),
                        local_path: existing.local_path.clone(),
                        size_bytes: existing.size_bytes,
                        sha256: existing.sha256.clone(),
                        status: SyncStatus::SkippedUpToDate,
                    });
                }
            }
        }

        // Construir rutas destino exclusivamente con PathBuf
        let target_dir: PathBuf = self
            .paths
            .component_tag_cache_dir(&component.id, &release.tag_name);
        tokio::fs::create_dir_all(&target_dir)
            .await
            .map_err(|source| DownloadError::Io {
                path: target_dir.clone(),
                source,
            })?;

        let safe_asset_filename = sanitize_path_segment(&asset.name);
        let final_path: PathBuf = target_dir.join(&safe_asset_filename);
        let part_path: PathBuf = target_dir.join(format!("{safe_asset_filename}.part"));

        let (downloaded_bytes, sha256_hex) = Box::pin(
            self.stream_asset_with_retries(asset, &gh.repo, &part_path, on_progress),
        )
        .await?;

        // Promover archivo temporal `.part` al `PathBuf` definitivo en caché sin borrar antes `final_path`
        if let Err(rename_err) = tokio::fs::rename(&part_path, &final_path).await {
            let old_path = final_path.with_extension("old");
            let moved_old = if tokio::fs::try_exists(&final_path).await.unwrap_or(false) {
                let _ = tokio::fs::remove_file(&old_path).await;
                tokio::fs::rename(&final_path, &old_path).await.is_ok()
            } else {
                false
            };
            if let Err(source) = tokio::fs::rename(&part_path, &final_path).await {
                if moved_old {
                    let _ = tokio::fs::rename(&old_path, &final_path).await;
                }
                return Err(DownloadError::Io {
                    path: final_path.clone(),
                    source: if moved_old { source } else { rename_err },
                });
            }
            if moved_old {
                let _ = tokio::fs::remove_file(&old_path).await;
            }
        }

        // Actualizar manifiesto bajo Mutex (recargando para no perder escrituras concurrentes)
        {
            let _guard = cache_manifest_mutex().lock().await;
            let mut manifest =
                CacheManifest::load_or_default(&self.paths.cache_manifest_file).await?;

            // Limpiar versión anterior en caché si cambió de repo o tag (ej. v0.9.5 -> nightly v10.0)
            if let Some(prev) = manifest.entries.get(&component.id) {
                if prev.local_path != final_path
                    && tokio::fs::try_exists(&prev.local_path).await.unwrap_or(false)
                    && is_strictly_inside_dir(&prev.local_path, &self.paths.cache_dir)
                {
                    if prev.local_path.is_dir() {
                        let _ = tokio::fs::remove_dir_all(&prev.local_path).await;
                    } else {
                        let _ = tokio::fs::remove_file(&prev.local_path).await;
                        if let Some(old_tag_dir) = prev.local_path.parent() {
                            if old_tag_dir != target_dir
                                && is_strictly_inside_dir(old_tag_dir, &self.paths.cache_dir)
                            {
                                let _ = tokio::fs::remove_dir(old_tag_dir).await;
                            }
                        }
                    }
                }
            }

            let now_unix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();

            let entry = CachedPackageEntry {
                component_id: component.id.clone(),
                repo: gh.repo.clone(),
                tag_name: release.tag_name.clone(),
                release_name: release.name.clone(),
                prerelease: release.prerelease,
                asset_id: asset.id,
                asset_name: asset.name.clone(),
                local_path: final_path.clone(),
                size_bytes: downloaded_bytes,
                sha256: sha256_hex.clone(),
                cached_at_unix_secs: now_unix,
            };

            manifest.entries.insert(component.id.clone(), entry);
            manifest.save(&self.paths.cache_manifest_file).await?;
        }

        Ok(DownloadOutcome {
            component_id: component.id.clone(),
            component_name: component.name.clone(),
            repo: gh.repo.clone(),
            tag_name: release.tag_name,
            asset_name: asset.name.clone(),
            local_path: final_path,
            size_bytes: downloaded_bytes,
            sha256: sha256_hex,
            status: SyncStatus::Downloaded,
        })
    }

    /// Elimina archivos temporales (`.part`, `.tmp`, `staging/`) y versiones antiguas en `packages/`
    /// que ya no correspondan a la entrada vigente de `cache_manifest.json` (ni al `OptiScaler.dll` custom activo).
    pub async fn cleanup_cache(&self) -> Result<CacheCleanupSummary, DownloadError> {
        self.paths.ensure_dirs().await?;
        let manifest = CacheManifest::load_or_default(&self.paths.cache_manifest_file).await?;
        let custom_opti = AppPaths::load_settings()
            .custom_optiscaler_dll
            .filter(|p| p.is_file());

        let mut active_files: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
        let mut active_dirs: Vec<PathBuf> = Vec::new();

        for entry in manifest.entries.values() {
            let norm = std::fs::canonicalize(&entry.local_path)
                .unwrap_or_else(|_| entry.local_path.clone());
            if entry.local_path.is_dir() {
                active_dirs.push(norm);
            } else {
                active_files.insert(norm);
            }
        }
        if let Some(custom_dll) = custom_opti {
            let norm = std::fs::canonicalize(&custom_dll).unwrap_or(custom_dll);
            active_files.insert(norm);
        }

        let mut removed_files: usize = 0;
        let mut removed_dirs: usize = 0;
        let mut freed_bytes: u64 = 0;

        // 1. Limpiar carpeta temporal `staging/` si quedó tras un cierre abrupto
        let staging_dir = self.paths.cache_dir.join("staging");
        if tokio::fs::try_exists(&staging_dir).await.unwrap_or(false) {
            for entry in WalkDir::new(&staging_dir)
                .contents_first(true)
                .into_iter()
                .filter_map(Result::ok)
            {
                if entry.file_type().is_file() {
                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    if std::fs::remove_file(entry.path()).is_ok() {
                        removed_files += 1;
                        freed_bytes += size;
                    }
                } else if entry.file_type().is_dir() && std::fs::remove_dir(entry.path()).is_ok() {
                    removed_dirs += 1;
                }
            }
        }

        // 2. Limpiar archivos temporales sueltos (`.tmp` / `.part`) en la raíz de caché
        if let Ok(read_dir) = std::fs::read_dir(&self.paths.cache_dir) {
            for entry in read_dir.filter_map(Result::ok) {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let lower = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if lower.ends_with(".part") || lower.ends_with(".tmp") {
                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    if std::fs::remove_file(&path).is_ok() {
                        removed_files += 1;
                        freed_bytes += size;
                    }
                }
            }
        }

        // 3. Limpiar versiones antiguas y temporales dentro de `packages/`
        for entry in WalkDir::new(&self.paths.packages_cache_dir)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let lower_name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let is_temp = lower_name.ends_with(".part") || lower_name.ends_with(".tmp");

            let norm = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            let is_active = !is_temp
                && (active_files.contains(&norm)
                    || active_dirs.iter().any(|dir| norm.starts_with(dir)));

            if !is_active {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                if std::fs::remove_file(path).is_ok() {
                    removed_files += 1;
                    freed_bytes += size;
                }
            }
        }

        // 4. Eliminar directorios vacíos sobrantes en `packages/` (de abajo hacia arriba)
        for entry in WalkDir::new(&self.paths.packages_cache_dir)
            .contents_first(true)
            .into_iter()
            .filter_map(Result::ok)
        {
            if entry.file_type().is_dir() && entry.path() != self.paths.packages_cache_dir {
                let is_empty = std::fs::read_dir(entry.path())
                    .map(|mut it| it.next().is_none())
                    .unwrap_or(false);
                if is_empty && std::fs::remove_dir(entry.path()).is_ok() {
                    removed_dirs += 1;
                }
            }
        }

        Ok(CacheCleanupSummary {
            removed_files,
            removed_dirs,
            freed_bytes,
        })
    }

    /// Elimina un componente de la caché local (disco + manifiesto) devolviendo los bytes liberados.
    pub async fn remove_from_cache(&self, component_id: &str) -> Result<u64, DownloadError> {
        let _guard = cache_manifest_mutex().lock().await;
        let mut manifest =
            CacheManifest::load_or_default(&self.paths.cache_manifest_file).await?;
        let mut freed_bytes: u64 = 0;

        if let Some(entry) = manifest.entries.remove(component_id) {
            if tokio::fs::try_exists(&entry.local_path).await.unwrap_or(false)
                && is_strictly_inside_dir(&entry.local_path, &self.paths.cache_dir)
            {
                let size = dir_or_file_size(&entry.local_path);
                let removed = if entry.local_path.is_dir() {
                    tokio::fs::remove_dir_all(&entry.local_path).await.is_ok()
                } else {
                    tokio::fs::remove_file(&entry.local_path).await.is_ok()
                };
                if removed {
                    freed_bytes += size;
                }
            }
        }

        // Limpiar también la carpeta del componente en packages/ si existe
        let comp_dir = self
            .paths
            .packages_cache_dir
            .join(sanitize_path_segment(component_id));
        if tokio::fs::try_exists(&comp_dir).await.unwrap_or(false)
            && is_strictly_inside_dir(&comp_dir, &self.paths.cache_dir)
        {
            let size = dir_or_file_size(&comp_dir);
            if tokio::fs::remove_dir_all(&comp_dir).await.is_ok() {
                freed_bytes += size;
            }
        }

        manifest.save(&self.paths.cache_manifest_file).await?;
        Ok(freed_bytes)
    }

    /// Sincroniza por ID un componente definido dentro de `SourcesCatalog`.
    pub async fn sync_component_by_id(
        &self,
        catalog: &SourcesCatalog,
        component_id: &str,
        force_redownload: bool,
    ) -> Result<DownloadOutcome, DownloadError> {
        let component = catalog
            .get_component(component_id)
            .ok_or_else(|| SourcesError::ComponentNotFound(component_id.to_string()))?;
        self.sync_component(component, force_redownload).await
    }

    /// Sincroniza todos los componentes habilitados de un preset (por ejemplo, `"Full Stack"`),
    /// acumulando resultados parciales aunque algún componente falle.
    pub async fn sync_preset(
        &self,
        catalog: &SourcesCatalog,
        preset_id_or_name: &str,
        force_redownload: bool,
    ) -> Result<Vec<DownloadOutcome>, DownloadError> {
        let components = catalog.resolve_preset(preset_id_or_name)?;
        let mut outcomes = Vec::with_capacity(components.len());
        let mut first_error: Option<DownloadError> = None;

        for component in components {
            match self.sync_component(component, force_redownload).await {
                Ok(outcome) => outcomes.push(outcome),
                Err(err) => {
                    eprintln!(
                        "[OptiDeck][warn] Error sincronizando '{}' en preset '{}': {err}",
                        component.id, preset_id_or_name
                    );
                    if first_error.is_none() {
                        first_error = Some(err);
                    }
                }
            }
        }

        if outcomes.is_empty() {
            if let Some(err) = first_error {
                return Err(err);
            }
        }

        Ok(outcomes)
    }

    /// Inspecciona localmente el estado de la caché persistente sin realizar llamadas de red.
    pub async fn inspect_cache(&self, catalog: &SourcesCatalog) -> Result<CacheOverview, DownloadError> {
        self.paths.ensure_dirs().await?;
        let manifest = CacheManifest::load_or_default(&self.paths.cache_manifest_file).await?;

        let mut total_files: usize = 0;
        let mut total_bytes: u64 = 0;

        for entry in WalkDir::new(&self.paths.cache_dir)
            .into_iter()
            .filter_map(Result::ok)
        {
            if entry.file_type().is_file() {
                total_files += 1;
                if let Ok(meta) = entry.metadata() {
                    total_bytes += meta.len();
                }
            }
        }

        let mut components = Vec::with_capacity(catalog.components.len());
        for comp in &catalog.components {
            let configured_repo = self
                .effective_github(comp)
                .map(|g| g.repo)
                .unwrap_or_else(|| "local".to_string());

            if let Some(cached) = manifest.entries.get(&comp.id) {
                let exists = tokio::fs::try_exists(&cached.local_path)
                    .await
                    .unwrap_or(false);
                let repo_matches = cached.repo == "local"
                    || cached.repo.eq_ignore_ascii_case(&configured_repo);
                components.push(ComponentCacheState {
                    component_id: comp.id.clone(),
                    configured_repo,
                    cached_tag: Some(cached.tag_name.clone()),
                    cached_asset: Some(cached.asset_name.clone()),
                    local_path: Some(cached.local_path.clone()),
                    is_file_present: exists,
                    repo_matches_cache: repo_matches,
                    size_bytes: Some(cached.size_bytes),
                });
            } else {
                components.push(ComponentCacheState {
                    component_id: comp.id.clone(),
                    configured_repo,
                    cached_tag: None,
                    cached_asset: None,
                    local_path: None,
                    is_file_present: false,
                    repo_matches_cache: false,
                    size_bytes: None,
                });
            }
        }

        Ok(CacheOverview {
            cache_root: self.paths.cache_dir.clone(),
            manifest_path: self.paths.cache_manifest_file.clone(),
            total_files,
            total_bytes,
            components,
        })
    }

    async fn get_release_json(
        &self,
        url: &str,
        repo_slug: &str,
    ) -> Result<GitHubRelease, DownloadError> {
        self.send_checked(url, repo_slug)
            .await?
            .json::<GitHubRelease>()
            .await
            .map_err(|source| DownloadError::Http {
                context: format!("parseando release JSON de {repo_slug}"),
                source,
            })
    }

    async fn send_checked(
        &self,
        url: &str,
        repo_slug: &str,
    ) -> Result<reqwest::Response, DownloadError> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|source| DownloadError::Http {
                context: url.to_string(),
                source,
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let headers = response.headers().clone();
            let body = response.text().await.unwrap_or_default();
            if let Some(mins) = detect_rate_limit(status, &headers, &body) {
                return Err(DownloadError::RateLimited {
                    reset_minutes: mins,
                });
            }
            return Err(DownloadError::GitHubApi {
                repo: repo_slug.to_string(),
                status: status.as_u16(),
                message: summarize_api_error(&body),
            });
        }

        Ok(response)
    }

    /// Reintenta hasta 2 veces la descarga en streaming cuando hay cortes de red o `error decoding response body`.
    async fn stream_asset_with_retries(
        &self,
        asset: &GitHubAsset,
        repo_slug: &str,
        part_path: &Path,
        on_progress: &(dyn Fn(u64, u64) + Send + Sync),
    ) -> Result<(u64, String), DownloadError> {
        let max_attempts = 2usize;
        let mut last_err: Option<DownloadError> = None;

        for attempt in 1..=max_attempts {
            if tokio::fs::try_exists(part_path).await.unwrap_or(false) {
                let _ = tokio::fs::remove_file(part_path).await;
            }
            match Box::pin(self.stream_asset_to_disk(asset, repo_slug, part_path, on_progress))
                .await
            {
                Ok(ok) => return Ok(ok),
                Err(err) => {
                    let retryable = matches!(
                        err,
                        DownloadError::Http { .. } | DownloadError::StreamTimeout { .. }
                    );
                    last_err = Some(err);
                    if !retryable || attempt == max_attempts {
                        break;
                    }
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }

        Err(last_err.unwrap_or_else(|| DownloadError::StreamTimeout {
            asset: asset.name.clone(),
        }))
    }

    /// Descarga en streaming un asset binario a `part_path`, enviando `Accept-Encoding: identity`,
    /// timeout de lectura de 30s por chunk, cálculo de SHA-256 al vuelo y eventos de progreso cada ~500 ms.
    async fn stream_asset_to_disk(
        &self,
        asset: &GitHubAsset,
        repo_slug: &str,
        part_path: &Path,
        on_progress: &(dyn Fn(u64, u64) + Send + Sync),
    ) -> Result<(u64, String), DownloadError> {
        let mut response = self
            .client
            .get(&asset.browser_download_url)
            .header(ACCEPT, "application/octet-stream")
            .header(ACCEPT_ENCODING, "identity")
            .send()
            .await
            .map_err(|source| DownloadError::Http {
                context: asset.browser_download_url.clone(),
                source,
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let headers = response.headers().clone();
            let body = response.text().await.unwrap_or_default();
            if let Some(mins) = detect_rate_limit(status, &headers, &body) {
                return Err(DownloadError::RateLimited {
                    reset_minutes: mins,
                });
            }
            return Err(DownloadError::GitHubApi {
                repo: repo_slug.to_string(),
                status: status.as_u16(),
                message: format!(
                    "Fallo descargando asset '{}': {}",
                    asset.name,
                    summarize_api_error(&body)
                ),
            });
        }

        let total_bytes = response.content_length().unwrap_or(asset.size);
        let mut file = tokio::fs::File::create(part_path)
            .await
            .map_err(|source| DownloadError::Io {
                path: part_path.to_path_buf(),
                source,
            })?;

        let mut hasher = Sha256::new();
        let mut written_bytes: u64 = 0;
        let mut last_emit = Instant::now() - Duration::from_secs(1);

        on_progress(0, total_bytes);

        loop {
            let chunk_res = tokio::time::timeout(Duration::from_secs(30), response.chunk())
                .await
                .map_err(|_| DownloadError::StreamTimeout {
                    asset: asset.name.clone(),
                })?;

            let Some(chunk) = chunk_res.map_err(|source| DownloadError::Http {
                context: format!("leyendo stream de '{}'", asset.name),
                source,
            })?
            else {
                break;
            };

            file.write_all(&chunk)
                .await
                .map_err(|source| DownloadError::Io {
                    path: part_path.to_path_buf(),
                    source,
                })?;
            hasher.update(&chunk);
            written_bytes += chunk.len() as u64;

            if last_emit.elapsed() >= Duration::from_millis(500) {
                on_progress(written_bytes, total_bytes);
                last_emit = Instant::now();
            }
        }

        on_progress(written_bytes, total_bytes.max(written_bytes));

        file.flush().await.map_err(|source| DownloadError::Io {
            path: part_path.to_path_buf(),
            source,
        })?;
        drop(file);

        if asset.size > 0 && written_bytes != asset.size {
            let _ = tokio::fs::remove_file(part_path).await;
            return Err(DownloadError::IntegrityMismatch {
                asset: asset.name.clone(),
                expected: format!("{} bytes", asset.size),
                actual: format!("{written_bytes} bytes"),
            });
        }

        let sha256_hex = bytes_to_hex(&hasher.finalize());

        if let Some(expected_sha256) = asset
            .digest
            .as_deref()
            .and_then(|d| d.strip_prefix("sha256:"))
        {
            if !sha256_hex.eq_ignore_ascii_case(expected_sha256.trim()) {
                let _ = tokio::fs::remove_file(part_path).await;
                return Err(DownloadError::IntegrityMismatch {
                    asset: asset.name.clone(),
                    expected: expected_sha256.trim().to_ascii_lowercase(),
                    actual: sha256_hex,
                });
            }
        }

        Ok((written_bytes, sha256_hex))
    }
}

/// Selecciona el mejor asset de una release según `AssetFilter`:
/// 1. Descarta cualquier asset cuyo nombre contenga alguna subcadena de `exclude_contains`.
/// 2. Filtra y ordena por prioridad de extensión en `preferred_extensions` (si se especificaron).
/// 3. Prioriza los assets que contengan alguna subcadena de `name_contains`.
pub fn select_best_asset<'a>(
    assets: &'a [GitHubAsset],
    filter: &AssetFilter,
) -> Option<&'a GitHubAsset> {
    let mut candidates: Vec<(bool, usize, &'a GitHubAsset)> = Vec::new();

    for asset in assets {
        let lower_name = asset.name.to_ascii_lowercase();

        // 1. Exclusiones explícitas
        if filter
            .exclude_contains
            .iter()
            .any(|ex| !ex.is_empty() && lower_name.contains(&ex.to_ascii_lowercase()))
        {
            continue;
        }

        // 2. Extensión permitida y rango de prioridad
        let ext_rank = if filter.preferred_extensions.is_empty() {
            0
        } else {
            let matched_pos = filter.preferred_extensions.iter().position(|ext| {
                let normalized_ext = if ext.starts_with('.') {
                    ext.to_ascii_lowercase()
                } else {
                    format!(".{}", ext.to_ascii_lowercase())
                };
                lower_name.ends_with(&normalized_ext)
            });

            match matched_pos {
                Some(rank) => rank,
                None => continue,
            }
        };

        // 3. Coincidencia de nombre preferido
        let matches_name = if filter.name_contains.is_empty() {
            true
        } else {
            filter
                .name_contains
                .iter()
                .any(|inc| !inc.is_empty() && lower_name.contains(&inc.to_ascii_lowercase()))
        };

        candidates.push((matches_name, ext_rank, asset));
    }

    // Ordenar: primero los que cumplen `name_contains` (true antes que false), luego menor `ext_rank`
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    candidates.first().map(|(_, _, asset)| *asset)
}

/// Verifica si la entrada en caché sigue vigente frente a la release remota y si el archivo local es íntegro.
async fn is_cache_entry_up_to_date(
    entry: &CachedPackageEntry,
    configured_repo: &str,
    remote_release: &GitHubRelease,
    remote_asset: &GitHubAsset,
) -> bool {
    if !entry.repo.eq_ignore_ascii_case(configured_repo) {
        return false;
    }
    if entry.tag_name != remote_release.tag_name {
        return false;
    }
    if entry.asset_name != remote_asset.name {
        return false;
    }

    let meta = match tokio::fs::metadata(&entry.local_path).await {
        Ok(m) if m.is_file() => m,
        _ => return false,
    };

    if meta.len() != entry.size_bytes {
        return false;
    }
    if remote_asset.size > 0 && meta.len() != remote_asset.size {
        return false;
    }

    // Verificación criptográfica SHA-256 del archivo en caché para garantizar que no esté truncado ni corrupto
    match compute_file_sha256(&entry.local_path).await {
        Ok(actual_hash) => actual_hash.eq_ignore_ascii_case(&entry.sha256),
        Err(_) => false,
    }
}

/// Calcula el hash SHA-256 de un archivo local referenciado por `&Path`.
pub async fn compute_file_sha256(path: &Path) -> Result<String, DownloadError> {
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|source| DownloadError::Io {
            path: path.to_path_buf(),
            source,
        })?;

    let mut hasher = Sha256::new();
    // Heap-allocated para no inflar el stack frame del Future async (evita STATUS_STACK_OVERFLOW en Windows)
    let mut buffer = vec![0u8; 64 * 1024];

    loop {
        let read = file
            .read(&mut buffer)
            .await
            .map_err(|source| DownloadError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(bytes_to_hex(&hasher.finalize()))
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn detect_rate_limit(status: StatusCode, headers: &HeaderMap, body: &str) -> Option<u64> {
    if status != StatusCode::FORBIDDEN && status != StatusCode::TOO_MANY_REQUESTS {
        return None;
    }
    let remaining_zero = headers
        .get("x-ratelimit-remaining")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim() == "0")
        .unwrap_or(false);
    let body_mentions_limit = body.to_ascii_lowercase().contains("rate limit");
    if !remaining_zero && !body_mentions_limit {
        return None;
    }

    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let reset_unix = headers
        .get("x-ratelimit-reset")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok());

    let mins = match reset_unix {
        Some(ts) if ts > now_unix => ((ts - now_unix) + 59) / 60,
        Some(_) => 1,
        None => 60,
    };
    Some(mins.clamp(1, 60))
}

fn summarize_api_error(raw_body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_body) {
        if let Some(msg) = val.get("message").and_then(|v| v.as_str()) {
            return msg.to_string();
        }
    }
    let trimmed = raw_body.trim();
    if trimmed.is_empty() {
        "Respuesta vacía del servidor".to_string()
    } else {
        trimmed.chars().take(240).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_selector_prioritizes_7z_and_excludes_symbols() {
        let assets = vec![
            GitHubAsset {
                id: 1,
                name: "OptiScaler_v0.7.7_symbols_pdb.7z".to_string(),
                size: 1000,
                browser_download_url: "https://example.com/1".to_string(),
                content_type: None,
                digest: None,
            },
            GitHubAsset {
                id: 2,
                name: "OptiScaler_v0.7.7.zip".to_string(),
                size: 2000,
                browser_download_url: "https://example.com/2".to_string(),
                content_type: None,
                digest: None,
            },
            GitHubAsset {
                id: 3,
                name: "OptiScaler_v0.7.7.7z".to_string(),
                size: 1800,
                browser_download_url: "https://example.com/3".to_string(),
                content_type: None,
                digest: None,
            },
        ];

        let filter = AssetFilter {
            preferred_extensions: vec![".7z".to_string(), ".zip".to_string()],
            name_contains: vec!["OptiScaler".to_string()],
            exclude_contains: vec!["pdb".to_string(), "symbols".to_string()],
        };

        let chosen = select_best_asset(&assets, &filter).expect("must select an asset");
        assert_eq!(chosen.id, 3);
    }

    #[test]
    fn github_release_deserializes_body_and_html_url() {
        let json = r###"{
            "tag_name": "v0.9.0",
            "name": "OptiScaler 0.9.0",
            "draft": false,
            "prerelease": true,
            "published_at": "2026-01-01T00:00:00Z",
            "html_url": "https://github.com/optiscaler/OptiScaler-nightly/releases/tag/v0.9.0",
            "body": "## Changes\n- Added FSR 4 support",
            "assets": []
        }"###;
        let rel: GitHubRelease = serde_json::from_str(json).expect("must parse release");
        assert_eq!(rel.tag_name, "v0.9.0");
        assert_eq!(
            rel.html_url,
            "https://github.com/optiscaler/OptiScaler-nightly/releases/tag/v0.9.0"
        );
        assert_eq!(
            rel.body.as_deref(),
            Some("## Changes\n- Added FSR 4 support")
        );

        let json_empty_body = r#"{
            "tag_name": "v0.9.1",
            "html_url": "https://github.com/example/repo/releases/tag/v0.9.1",
            "body": null,
            "assets": []
        }"#;
        let rel2: GitHubRelease =
            serde_json::from_str(json_empty_body).expect("must parse null body");
        assert_eq!(rel2.body, None);
    }

    #[tokio::test]
    async fn cleanup_cache_removes_temp_and_old_versions_while_preserving_active() {
        let root = std::env::temp_dir().join("optimanager_test_cleanup_cache");
        let _ = std::fs::remove_dir_all(&root);

        let paths = AppPaths::from_roots(root.join("cfg"), root.join("cache"));
        paths.ensure_dirs().await.unwrap();

        // 1. Versión activa (archivo) registrada en cache_manifest.json
        let active_dir = paths.component_tag_cache_dir("optiscaler", "v0.9.0");
        std::fs::create_dir_all(&active_dir).unwrap();
        let active_file = active_dir.join("OptiScaler_v0.9.0.7z");
        std::fs::write(&active_file, vec![1u8; 4096]).unwrap();

        // 2. Versión activa local (carpeta) registrada en cache_manifest.json
        let local_dir = paths.packages_cache_dir.join("deltafg31").join("local");
        std::fs::create_dir_all(&local_dir).unwrap();
        let local_dll = local_dir.join("DeltaFG31.dll");
        std::fs::write(&local_dll, vec![2u8; 1024]).unwrap();

        let mut manifest = CacheManifest::default();
        manifest.entries.insert(
            "optiscaler".to_string(),
            CachedPackageEntry {
                component_id: "optiscaler".to_string(),
                repo: "optiscaler/OptiScaler-nightly".to_string(),
                tag_name: "v0.9.0".to_string(),
                release_name: None,
                prerelease: true,
                asset_id: 1,
                asset_name: "OptiScaler_v0.9.0.7z".to_string(),
                local_path: active_file.clone(),
                size_bytes: 4096,
                sha256: String::new(),
                cached_at_unix_secs: 0,
            },
        );
        manifest.entries.insert(
            "deltafg31".to_string(),
            CachedPackageEntry {
                component_id: "deltafg31".to_string(),
                repo: "local".to_string(),
                tag_name: "local".to_string(),
                release_name: None,
                prerelease: false,
                asset_id: 0,
                asset_name: "DeltaFG31".to_string(),
                local_path: local_dir.clone(),
                size_bytes: 1024,
                sha256: String::new(),
                cached_at_unix_secs: 0,
            },
        );
        manifest.save(&paths.cache_manifest_file).await.unwrap();

        // 3. Versión antigua huérfana, archivo .part y carpeta staging/
        let old_dir = paths.component_tag_cache_dir("optiscaler", "v0.7.0");
        std::fs::create_dir_all(&old_dir).unwrap();
        let old_file = old_dir.join("OptiScaler_v0.7.0.7z");
        std::fs::write(&old_file, vec![3u8; 2048]).unwrap();

        let part_file = active_dir.join("OptiScaler_v0.9.0.7z.part");
        std::fs::write(&part_file, vec![4u8; 512]).unwrap();

        let staging_dir = paths.cache_dir.join("staging").join("install-999");
        std::fs::create_dir_all(&staging_dir).unwrap();
        std::fs::write(staging_dir.join("temp.dll"), vec![5u8; 1000]).unwrap();

        let dl = PackageDownloader::with_paths(paths.clone(), None).unwrap();
        let summary = dl.cleanup_cache().await.expect("cleanup must succeed");

        assert_eq!(summary.removed_files, 3);
        assert_eq!(summary.freed_bytes, 2048 + 512 + 1000);
        assert!(summary.removed_dirs >= 2);

        // Activos intactos
        assert!(active_file.exists());
        assert!(local_dll.exists());
        assert!(paths.cache_manifest_file.exists());

        // Obsoletos y temporales eliminados
        assert!(!old_file.exists());
        assert!(!old_dir.exists());
        assert!(!part_file.exists());
        assert!(!paths.cache_dir.join("staging").exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    /// Prueba de red real (ignorada por defecto): `cargo test live_update -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn live_update_does_not_panic() {
        let root = std::env::temp_dir().join("optimanager_live_cache");
        let _ = std::fs::remove_dir_all(&root);
        let paths = AppPaths::from_roots(root.join("cfg"), root.join("cache"));
        let catalog = SourcesCatalog::default_bundled().expect("catalog");
        let dl = PackageDownloader::with_paths(paths, None).expect("downloader");
        for comp in catalog.components.iter().filter(|c| c.enabled) {
            match dl.sync_component(comp, false).await {
                Ok(o) => println!("OK  {} => {} {} ({} bytes)", comp.id, o.tag_name, o.asset_name, o.size_bytes),
                Err(e) => println!("ERR {} => {}", comp.id, e),
            }
        }
    }
}
