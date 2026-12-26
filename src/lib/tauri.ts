import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppSettings,
  CacheCleanupSummary,
  CacheStatus,
  CatalogViewPayload,
  CustomModInput,
  DownloadOutcome,
  GameStatus,
  ImportCustomModsPayload,
  LaunchOptionsPayload,
  QuickIniConfig,
  UpdateAllGamesSummary,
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

export const getLaunchOptions = (proxyDll: string) =>
  invoke<LaunchOptionsPayload>("get_launch_options", { proxyDll });

export const launchGameExe = (exePath: string) =>
  invoke<void>("launch_game_exe", { exePath });

export const readOptiScalerIni = (targetDir: string) =>
  invoke<QuickIniConfig>("read_optiscaler_ini", { targetDir });

export const writeOptiScalerIni = (targetDir: string, config: QuickIniConfig) =>
  invoke<void>("write_optiscaler_ini", { targetDir, config });

export const readImageDataUrl = (path: string) =>
  invoke<string>("read_image_data_url", { path });

export const extractExeIconDataUrl = (exePath: string) =>
  invoke<string | null>("extract_exe_icon_data_url", { exePath });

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
