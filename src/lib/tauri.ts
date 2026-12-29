import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppSettings,
  CacheCleanupSummary,
  CacheStatus,
  CatalogViewPayload,
  CustomModInput,
  DiscoveredGame,
  DownloadOutcome,
  GameStatus,
  HotSwapDllKind,
  ImportCustomModsPayload,
  IniPreset,
  InstalledSummary,
  LaunchOptionsPayload,
  OptiScalerLogPayload,
  QuickIniConfig,
  StoredDllVersion,
  UpdateAllGamesSummary,
  UpscalerDllKind,
} from "../types/catalog";

export const getCatalogView = () => invoke<CatalogViewPayload>("get_catalog_view");

export const addCustomMod = (input: CustomModInput) =>
  invoke<CatalogViewPayload>("add_custom_mod", { input });

export const removeCustomMod = (componentId: string) =>
  invoke<CatalogViewPayload>("remove_custom_mod", { componentId });

export const exportCustomMods = (destPath: string) =>
  invoke<number>("export_custom_mods", { destPath });

export const importCustomMods = (sourcePath: string) =>
  invoke<ImportCustomModsPayload>("import_custom_mods", { sourcePath });

export const syncPreset = (presetId: string, forceRedownload = false) =>
  invoke<DownloadOutcome[]>("sync_preset", { presetId, forceRedownload });

export const checkCacheStatus = () => invoke<CacheStatus>("check_cache_status");

export const cleanupCache = () => invoke<CacheCleanupSummary>("cleanup_cache");

export const updateCache = (componentIds?: string[]) =>
  invoke<{
    downloaded: number;
    skipped: number;
    failed: number;
    rate_limit_reset_minutes?: number | null;
  }>("update_cache", {
    componentIds: componentIds ?? null,
  });

export const deleteCachedComponent = (componentId: string) =>
  invoke<number>("delete_cached_component", { componentId });

export const getAppSettings = () => invoke<AppSettings>("get_app_settings");

export const setAppLanguage = (language: "es" | "en") =>
  invoke<string>("set_app_language", { language });

export const setGithubToken = (token: string | null) =>
  invoke<boolean>("set_github_token", { token });

export const importCustomOptiScalerDll = (dllPath: string) =>
  invoke<string>("import_custom_optiscaler_dll", { dllPath });

export const clearCustomOptiScalerDll = () =>
  invoke<void>("clear_custom_optiscaler_dll");

export const setOptiScalerChannel = (channelId: string | null) =>
  invoke<string | null>("set_optiscaler_channel", { channelId });

export const setCacheDirectory = (path: string | null) =>
  invoke<string>("set_cache_directory", { path });

export interface PortableExportResult {
  pack_dir: string;
  files_exported: number;
  total_bytes: number;
  included_setup_bat: boolean;
}

export const exportPortablePack = (
  destDir: string,
  selectedComponentIds: string[],
  includeSetupBat: boolean
) =>
  invoke<PortableExportResult>("export_portable_pack", {
    destDir,
    selectedComponentIds,
    includeSetupBat,
  });

export const openFolderInExplorer = (path: string) =>
  invoke<void>("open_folder_in_explorer", { path });

export const openExternalUrl = (url: string) =>
  invoke<void>("open_external_url", { url });

export const importLocalModsFolder = (folderPath: string) =>
  invoke<{ imported_ids: string[]; total_bytes: number }>("import_local_mods_folder", {
    folderPath,
  });

export const getGameStatus = (gameRoot: string) =>
  invoke<GameStatus>("get_game_status", { gameRoot });

export const setGameExeOverride = (
  gameRoot: string,
  exePath: string | null
) => invoke<string | null>("set_game_exe_override", { gameRoot, exePath });

export const getLaunchOptions = (proxyDll: string) =>
  invoke<LaunchOptionsPayload>("get_launch_options", { proxyDll });

export const launchGameExe = (exePath: string) =>
  invoke<void>("launch_game_exe", { exePath });

export const getGlobalIniConfig = () =>
  invoke<QuickIniConfig>("get_global_ini_config");

export const saveGlobalIniConfig = (config: QuickIniConfig) =>
  invoke<void>("save_global_ini_config", { config });

export const readOptiScalerIni = (targetDir: string) =>
  invoke<QuickIniConfig>("read_optiscaler_ini", { targetDir });

export const writeOptiScalerIni = (targetDir: string, config: QuickIniConfig) =>
  invoke<void>("write_optiscaler_ini", { targetDir, config });

export const hotSwapProxyDll = (targetDir: string, newProxyDll: string) =>
  invoke<InstalledSummary>("hot_swap_proxy_dll", { targetDir, newProxyDll });

export const hotSwapGameDll = (
  targetDir: string,
  kind: HotSwapDllKind,
  sourceDllPath: string
) =>
  invoke<string>("hot_swap_game_dll", {
    targetDir,
    kind,
    sourceDllPath,
  });

export const listIniPresets = () => invoke<IniPreset[]>("list_ini_presets");

export const saveIniPreset = (
  name: string,
  config: QuickIniConfig,
  id?: string | null
) => invoke<IniPreset[]>("save_ini_preset", { name, config, id: id ?? null });

export const renameIniPreset = (id: string, newName: string) =>
  invoke<IniPreset[]>("rename_ini_preset", { id, newName });

export const deleteIniPreset = (id: string) =>
  invoke<IniPreset[]>("delete_ini_preset", { id });

export const listDllVersions = () =>
  invoke<StoredDllVersion[]>("list_dll_versions");

export const importDllVersion = (
  kind: UpscalerDllKind,
  label: string,
  dllPath: string
) => invoke<StoredDllVersion>("import_dll_version", { kind, label, dllPath });

export const deleteDllVersion = (versionId: string) =>
  invoke<void>("delete_dll_version", { versionId });

export const getGameDllOverrides = (targetDir: string) =>
  invoke<Record<string, string>>("get_game_dll_overrides", { targetDir });

export const applyGameDllOverride = (
  targetDir: string,
  kind: UpscalerDllKind,
  versionId: string | null
) =>
  invoke<Record<string, string>>("apply_game_dll_override", {
    targetDir,
    kind,
    versionId,
  });

export const readImageDataUrl = (path: string) =>
  invoke<string>("read_image_data_url", { path });

export const extractExeIconDataUrl = (exePath: string) =>
  invoke<string | null>("extract_exe_icon_data_url", { exePath });

export const scanGameLibraries = () =>
  invoke<DiscoveredGame[]>("scan_game_libraries");

export const readOptiScalerLog = (targetDir: string) =>
  invoke<OptiScalerLogPayload>("read_optiscaler_log", { targetDir });

export const installToGame = (
  gameRoot: string,
  presetId: string,
  proxyDll: string,
  selectedComponentIds: string[]
) =>
  invoke("install_to_game", {
    gameRoot,
    presetId,
    proxyDll,
    selectedComponentIds,
  });

export const updateAllGames = (gameRoots: string[]) =>
  invoke<UpdateAllGamesSummary>("update_all_games", { gameRoots });

export const uninstallFromGame = (targetDir: string) =>
  invoke("uninstall_from_game", { targetDir });

export async function pickFolder(title?: string): Promise<string | null> {
  const selected = await open({ multiple: false, directory: true, title });
  return typeof selected === "string" ? selected : null;
}

export async function pickImageFile(title?: string): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title,
    filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickDllFile(title?: string): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title,
    filters: [{ name: "OptiScaler DLL", extensions: ["dll"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickExeFile(
  title?: string,
  defaultPath?: string
): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title,
    defaultPath,
    filters: [{ name: "Executable", extensions: ["exe"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickJsonFile(title?: string): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title,
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function saveJsonFile(
  title?: string,
  defaultPath = "custom_mods.json"
): Promise<string | null> {
  const selected = await save({
    title,
    defaultPath,
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export const pickGameFolder = (title?: string) => pickFolder(title);
