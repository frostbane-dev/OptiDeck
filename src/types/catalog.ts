export type ComponentCategory =
  | "upscaler_core"
  | "frame_generation"
  | "xess_library"
  | "dlss_and_mods";

export interface AssetFilter {
  preferred_extensions: string[];
  name_contains: string[];
  exclude_contains: string[];
}

export interface GitHubChannel {
  id: string;
  label: string;
  repo: string;
  include_prereleases: boolean;
  tag_pin?: string | null;
}

export interface GitHubSourceConfig {
  repo: string;
  known_forks: string[];
  channels?: GitHubChannel[];
  tag_pin: string | null;
  include_prereleases: boolean;
  asset_filter: AssetFilter;
}

export type SourceType = "github" | "local_import";

export interface LocalImportConfig {
  folder_hints: string[];
  file_hints: string[];
  local_path?: string | null;
}

export interface ComponentSource {
  id: string;
  name: string;
  category: ComponentCategory;
  description: string;
  enabled: boolean;
  source_type?: SourceType;
  install_subdir?: string | null;
  github?: GitHubSourceConfig | null;
  local_import?: LocalImportConfig | null;
  expected_files: string[];
  user_custom?: boolean;
}

export interface CustomModInput {
  name: string;
  repo: string;
  install_subdir: string;
  asset_pattern?: string | null;
  description?: string | null;
}

export interface ComponentPreset {
  id: string;
  name: string;
  description: string;
  component_ids: string[];
}

export interface SourcesCatalog {
  schema_version: number;
  catalog_name: string;
  components: ComponentSource[];
  presets: ComponentPreset[];
}

export interface ComponentCacheState {
  component_id: string;
  configured_repo: string;
  cached_tag: string | null;
  cached_asset: string | null;
  local_path: string | null;
  is_file_present: boolean;
  repo_matches_cache: boolean;
  size_bytes: number | null;
}

export interface CacheOverview {
  cache_root: string;
  manifest_path: string;
  total_files: number;
  total_bytes: number;
  components: ComponentCacheState[];
}

export interface CacheCleanupSummary {
  removed_files: number;
  removed_dirs: number;
  freed_bytes: number;
}

export interface CatalogViewPayload {
  catalog: SourcesCatalog;
  sources_path: string;
  cache: CacheOverview;
}

export interface RemoteReleaseInfo {
  tag_name: string;
  size_bytes: number;
  release_notes?: string | null;
  release_url?: string | null;
}

export interface CacheStatus {
  state: "up_to_date" | "update_available" | "unknown";
  pending: string[];
  unreachable: string[];
  remote_versions?: Record<string, RemoteReleaseInfo>;
  rate_limit_reset_minutes?: number | null;
}

export interface CacheDownloadProgress {
  component_id: string;
  downloaded_bytes: number;
  total_bytes: number;
}

export interface RecentGame {
  path: string;
  exe_name: string;
  exe_path?: string;
  display_name?: string;
  source?: string;
  target_install_dir?: string;
  last_opened: number;
  cover_data_url?: string | null;
  icon_data_url?: string | null;
  detected_anticheat?: string[];
  installed_version?: string | null;
  installed_preset?: string | null;
  installed_proxy?: string | null;
  installed_files_count?: number | null;
  has_existing_opti?: boolean;
}

export interface DiscoveredGame {
  name: string;
  install_dir: string;
  source: string;
  app_id?: string | null;
  cover_path?: string | null;
}

export interface OptiScalerLogPayload {
  exists: boolean;
  log_path: string;
  content: string;
  size_bytes: number;
  modified_unix_secs?: number | null;
  truncated: boolean;
}

export interface EnvVarPair {
  key: string;
  value: string;
}

export interface LaunchOptionsPayload {
  is_linux: boolean;
  command: string;
  steam_command: string;
  heroic_env_vars: EnvVarPair[];
}

export interface HeroicNvapiCheck {
  is_heroic_game: boolean;
  app_name?: string | null;
  missing_auto_install_nvapi: boolean;
  missing_nvapi64_dll: boolean;
  wine_prefix?: string | null;
}

export interface CustomModsImportSummary {
  imported: number;
  skipped_duplicates: number;
  skipped_invalid: number;
  total_custom_mods: number;
}

export interface ImportCustomModsPayload {
  summary: CustomModsImportSummary;
  view: CatalogViewPayload;
}

export interface GameUpdateEntry {
  game_root: string;
  game_name: string;
  status: "updated" | "skipped" | "failed";
  detail: string;
}

export interface UpdateAllGamesSummary {
  updated: number;
  skipped: number;
  failed: number;
  results: GameUpdateEntry[];
}

export interface QuickIniConfig {
  overlay_menu: boolean;
  show_fps: boolean;
  dxgi_spoof: boolean;
  override_sharpness: boolean;
  sharpness: number;
  hdr_enabled: boolean;
  shortcut_key: string;
  fps_cap: number;
  dx12_upscaler: string;
  fg_type: string;
  streamline_spoofing: boolean;
  load_asi_plugins: boolean;
}

export interface IniPreset {
  id: string;
  name: string;
  config: QuickIniConfig;
}

export type UpscalerDllKind = "fsr" | "dlss" | "xess";

export type HotSwapDllKind = UpscalerDllKind | "proxy";

export interface StoredDllVersion {
  id: string;
  kind: UpscalerDllKind;
  dll_name: string;
  label: string;
  file_path: string;
  size_bytes: number;
  sha256: string;
  added_at_unix_secs: number;
}

export interface BenchmarkRun {
  id: string;
  label: string;
  fileName: string;
  source: "MangoHud" | "CapFrameX" | "MSI Afterburner" | "CSV" | "JSON";
  avgFps: number;
  low1Fps: number;
  low01Fps: number;
  avgFrametimeMs: number;
  samples: number;
  importedAt: number;
}

export interface AppSettings {
  custom_cache_dir: string | null;
  language: "es" | "en";
  github_token?: string | null;
  custom_optiscaler_dll?: string | null;
  optiscaler_channel?: string | null;
}

export interface InstalledSummary {
  bundle_version: string;
  preset_name: string;
  proxy_dll: string;
  optiscaler_version: string | null;
  files_count: number;
  component_ids?: string[];
}

export interface GameStatus {
  report: {
    game_root: string;
    primary_exe: { file_name: string; exe_path: string };
    target_install_dir: string;
    proxy_recommendation: {
      recommended_proxy: string;
      reason: string;
      conflicting_proxies: string[];
    };
    detected_files: { reshade_detected: boolean };
    has_existing_opti_install: boolean;
    detected_anticheat?: string[];
  };
  installed: InstalledSummary | null;
  all_proxies: string[];
  custom_exe_selected?: boolean;
  is_linux?: boolean;
  heroic_nvapi_check?: HeroicNvapiCheck | null;
}

export interface LogLine {
  level: "info" | "success" | "warn" | "error";
  message: string;
  time: string;
  code?: string;
  params?: Record<string, unknown>;
}

export type SyncStatus = "downloaded" | "skipped_up_to_date";

export interface DownloadOutcome {
  component_id: string;
  component_name: string;
  repo: string;
  tag_name: string;
  asset_name: string;
  local_path: string;
  size_bytes: number;
  sha256: string;
  status: SyncStatus;
}
