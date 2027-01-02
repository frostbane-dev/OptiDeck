import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { Update } from "@tauri-apps/plugin-updater";
import pkg from "../package.json";
import { AppUpdateBanner } from "./components/AppUpdateBanner";
import { BenchmarksView } from "./components/BenchmarksView";
import { DownloadsView } from "./components/DownloadsView";
import { GamesView } from "./components/GamesView";
import {
  ChartIcon,
  DownloadIcon,
  FolderIcon,
  GamepadIcon,
  OptiLogo,
  TerminalIcon,
} from "./components/Icons";
import { LogView } from "./components/LogView";
import { OptiScalerLogModal } from "./components/OptiScalerLogModal";
import { ScanLibrariesModal } from "./components/ScanLibrariesModal";
import { WelcomeModal } from "./components/WelcomeModal";
import { STRINGS, type Lang } from "./i18n";
import {
  addCustomMod,
  applyGameDllOverride,
  checkCacheStatus,
  cleanupCache,
  clearCustomOptiScalerDll,
  deleteCachedComponent,
  deleteDllVersion,
  deleteIniPreset,
  exportCustomMods,
  exportPortablePack,
  extractExeIconDataUrl,
  getAppSettings,
  getCatalogView,
  getGameDllOverrides,
  getGameStatus,
  getGlobalIniConfig,
  getLaunchOptions,
  hotSwapGameDll,
  hotSwapProxyDll,
  importCustomMods,
  importCustomOptiScalerDll,
  importDllVersion,
  importLocalModsFolder,
  installToGame,
  launchGameExe,
  listDllVersions,
  listIniPresets,
  openExternalUrl,
  openFolderInExplorer,
  pickDllFile,
  pickExeFile,
  pickFolder,
  pickGameFolder,
  pickImageFile,
  pickJsonFile,
  readImageDataUrl,
  readOptiScalerIni,
  removeCustomMod,
  renameIniPreset,
  saveGlobalIniConfig,
  saveIniPreset,
  saveJsonFile,
  setAppLanguage,
  setCacheDirectory,
  setGameExeOverride,
  setGithubToken,
  setOptiScalerChannel,
  uninstallFromGame,
  updateAllGames,
  updateCache,
  writeOptiScalerIni,
} from "./lib/tauri";
import type {
  BenchmarkRun,
  CacheDownloadProgress,
  CacheStatus,
  CatalogViewPayload,
  CustomModInput,
  DiscoveredGame,
  GameStatus,
  HotSwapDllKind,
  IniPreset,
  LaunchOptionsPayload,
  LogLine,
  QuickIniConfig,
  RecentGame,
  StoredDllVersion,
  UpdateAllGamesSummary,
  UpscalerDllKind,
} from "./types/catalog";

type Tab = "games" | "downloads" | "benchmarks" | "logs";
type Busy =
  | "install"
  | "uninstall"
  | "update_all"
  | "cache"
  | "scan"
  | "import"
  | "export"
  | null;

const RECOMMENDED_DOWNLOAD_IDS = [
  "optiscaler",
  "dlssg-to-fsr3",
  "dlssg_to_xefg",
  "xess-sdk",
  "optipatcher-mods",
  "mfg-unlocker",
  "anr-fg",
  "dittosr",
  "noexcuse-fg",
];

const MAX_RECENT_GAMES = 128;
const RECENT_STORAGE_KEY = "optideck_recent_games_v1";
const LEGACY_RECENT_STORAGE_KEY = "optimanager_recent_games_v1";
const WELCOME_DISMISSED_KEY = "optideck_welcome_dismissed_v1";
const LEGACY_WELCOME_DISMISSED_KEY = "optimanager_welcome_dismissed_v1";
const BENCHMARKS_STORAGE_KEY = "optideck_benchmarks_v1";

function loadBenchmarks(): BenchmarkRun[] {
  try {
    const raw = localStorage.getItem(BENCHMARKS_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function saveBenchmarks(runs: BenchmarkRun[]) {
  try {
    localStorage.setItem(BENCHMARKS_STORAGE_KEY, JSON.stringify(runs));
  } catch {
    /* ignore quota errors */
  }
}

const now = () => new Date().toLocaleTimeString("es-ES", { hour12: false });

function isCachedAndUpToDate(
  id: string,
  view: CatalogViewPayload | null,
  status: CacheStatus | null
): boolean {
  if (!view) return false;
  const cState = view.cache.components.find((c) => c.component_id === id);
  if (!cState?.is_file_present || cState.repo_matches_cache === false) {
    return false;
  }
  const remote = status?.remote_versions?.[id];
  const hasPendingUpdate =
    Boolean(status?.pending?.includes(id)) ||
    Boolean(remote && cState.cached_tag !== remote.tag_name);
  return !hasPendingUpdate;
}

function readMigratedStorageItem(key: string, legacyKey: string): string | null {
  try {
    const current = localStorage.getItem(key);
    if (current !== null) return current;
    const legacy = localStorage.getItem(legacyKey);
    if (legacy !== null) {
      try {
        localStorage.setItem(key, legacy);
      } catch {
        /* ignore quota errors */
      }
      return legacy;
    }
    return null;
  } catch {
    return null;
  }
}

function formatTotalSize(bytes: number | undefined): string {
  if (!bytes || bytes <= 0) return "0 MB";
  const mb = bytes / (1024 * 1024);
  if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
  return `${mb.toFixed(1)} MB`;
}

function loadRecentGames(): RecentGame[] {
  try {
    const raw = readMigratedStorageItem(
      RECENT_STORAGE_KEY,
      LEGACY_RECENT_STORAGE_KEY
    );
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.slice(0, MAX_RECENT_GAMES) : [];
  } catch {
    return [];
  }
}

function saveRecentGames(list: RecentGame[]) {
  try {
    localStorage.setItem(RECENT_STORAGE_KEY, JSON.stringify(list));
  } catch {
    /* ignore quota errors */
  }
}

export default function App() {
  const [lang, setLang] = useState<Lang>("es");
  const [tab, setTab] = useState<Tab>("games");
  const [cacheStatus, setCacheStatus] = useState<CacheStatus | null>(null);
  const [catalogView, setCatalogView] = useState<CatalogViewPayload | null>(null);

  const [selectedDownloadIds, setSelectedDownloadIds] = useState<string[]>(
    RECOMMENDED_DOWNLOAD_IDS
  );
  const hasManualSelectionRef = useRef(false);
  const prevTabRef = useRef<Tab>("games");
  const [presetId, setPresetId] = useState("standard");
  const [selectedInstallIds, setSelectedInstallIds] = useState<string[]>([
    "optiscaler",
    "dlssg-to-fsr3",
    "dlssg_to_xefg",
    "xess-sdk",
  ]);

  const [game, setGame] = useState<GameStatus | null>(null);
  const [recentGames, setRecentGames] = useState<RecentGame[]>(loadRecentGames);
  const [proxy, setProxy] = useState("dxgi.dll");
  const [isLinux, setIsLinux] = useState(false);
  const [launchOpts, setLaunchOpts] = useState<LaunchOptionsPayload | null>(null);
  const [copied, setCopied] = useState(false);

  const [iniConfig, setIniConfig] = useState<QuickIniConfig | null>(null);
  const [iniSaved, setIniSaved] = useState(false);
  const [globalIniConfig, setGlobalIniConfig] = useState<QuickIniConfig | null>(null);
  const [globalIniSaved, setGlobalIniSaved] = useState(false);
  const [iniPresets, setIniPresets] = useState<IniPreset[]>([]);
  const [dllVersions, setDllVersions] = useState<StoredDllVersion[]>([]);
  const [gameDllOverrides, setGameDllOverrides] = useState<Record<string, string>>({});
  const [dllNotice, setDllNotice] = useState<string | null>(null);
  const [benchmarkRuns, setBenchmarkRuns] = useState<BenchmarkRun[]>(loadBenchmarks);

  const [busy, setBusy] = useState<Busy>(null);
  const [cleanupNotice, setCleanupNotice] = useState<string | null>(null);
  const [customModsNotice, setCustomModsNotice] = useState<string | null>(null);
  const [updateAllSummary, setUpdateAllSummary] =
    useState<UpdateAllGamesSummary | null>(null);
  const [dragOver, setDragOver] = useState(false);
  const [includeSetupBat, setIncludeSetupBat] = useState(true);
  const [lastExportDir, setLastExportDir] = useState<string | null>(null);
  const [hasGithubToken, setHasGithubToken] = useState(false);
  const [hasCustomOptiDll, setHasCustomOptiDll] = useState(false);
  const [optiScalerChannel, setOptiScalerChannelState] = useState<string | null>(null);
  const [rateLimitMinutes, setRateLimitMinutes] = useState<number | null>(null);
  const [welcomeOpen, setWelcomeOpen] = useState<boolean>(() => {
    return (
      readMigratedStorageItem(
        WELCOME_DISMISSED_KEY,
        LEGACY_WELCOME_DISMISSED_KEY
      ) !== "1"
    );
  });
  const [welcomeDismissed, setWelcomeDismissed] = useState<boolean>(() => {
    return (
      readMigratedStorageItem(
        WELCOME_DISMISSED_KEY,
        LEGACY_WELCOME_DISMISSED_KEY
      ) === "1"
    );
  });
  const [activeProgress, setActiveProgress] =
    useState<CacheDownloadProgress | null>(null);
  const [logs, setLogs] = useState<LogLine[]>([]);
  const [scanModalOpen, setScanModalOpen] = useState(false);
  const [appVersion, setAppVersion] = useState<string>(pkg.version);
  const [appUpdate, setAppUpdate] = useState<Update | null>(null);
  const [logModalTarget, setLogModalTarget] = useState<{
    title: string;
    targetDir: string;
  } | null>(null);

  const t = STRINGS[lang];

  const pushLog = useCallback(
    (
      level: LogLine["level"],
      message: string,
      code?: string,
      params?: Record<string, unknown>
    ) => {
      setLogs((prev) => [
        ...prev.slice(-499),
        { level, message, time: now(), code, params },
      ]);
    },
    []
  );

  const refreshCatalog = useCallback(async () => {
    try {
      const view = await getCatalogView();
      setCatalogView(view);
      return view;
    } catch {
      return null;
    }
  }, []);

  const refreshCacheStatus = useCallback(async (): Promise<CacheStatus> => {
    try {
      const st = await checkCacheStatus();
      setCacheStatus(st);
      setRateLimitMinutes(st.rate_limit_reset_minutes ?? null);
      return st;
    } catch (e) {
      const fallback: CacheStatus = {
        state: "unknown",
        pending: [],
        unreachable: [String(e)],
      };
      setCacheStatus(fallback);
      return fallback;
    }
  }, []);

  const rememberRecentGame = useCallback(
    (
      path: string,
      exeName: string,
      exePath: string,
      iconUrl: string | null,
      detectedAnticheat: string[],
      extra?: {
        display_name?: string;
        source?: string;
        target_install_dir?: string;
        cover_data_url?: string | null;
        installed_version?: string | null;
        installed_preset?: string | null;
        installed_proxy?: string | null;
        installed_files_count?: number | null;
        has_existing_opti?: boolean;
      }
    ) => {
      const normKey = path.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
      setRecentGames((prev) => {
        const existing = prev.find(
          (g) =>
            g.path.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase() ===
            normKey
        );
        const next: RecentGame[] = [
          {
            path,
            exe_name: exeName,
            exe_path: exePath,
            display_name: extra?.display_name ?? existing?.display_name,
            source: extra?.source ?? existing?.source,
            target_install_dir:
              extra?.target_install_dir ?? existing?.target_install_dir,
            last_opened: Date.now(),
            cover_data_url:
              extra?.cover_data_url !== undefined
                ? extra.cover_data_url
                : (existing?.cover_data_url ?? null),
            icon_data_url: iconUrl ?? existing?.icon_data_url ?? null,
            detected_anticheat: detectedAnticheat,
            installed_version:
              extra?.installed_version !== undefined
                ? extra.installed_version
                : existing?.installed_version,
            installed_preset:
              extra?.installed_preset !== undefined
                ? extra.installed_preset
                : existing?.installed_preset,
            installed_proxy:
              extra?.installed_proxy !== undefined
                ? extra.installed_proxy
                : existing?.installed_proxy,
            installed_files_count:
              extra?.installed_files_count !== undefined
                ? extra.installed_files_count
                : existing?.installed_files_count,
            has_existing_opti:
              extra?.has_existing_opti !== undefined
                ? extra.has_existing_opti
                : existing?.has_existing_opti,
          },
          ...prev.filter(
            (g) =>
              g.path.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase() !==
              normKey
          ),
        ].slice(0, MAX_RECENT_GAMES);
        saveRecentGames(next);
        return next;
      });
    },
    []
  );

  const loadGame = useCallback(
    async (path: string) => {
      setBusy("scan");
      try {
        const status = await getGameStatus(path);
        setGame(status);
        setProxy(
          status.installed?.proxy_dll ??
            status.report.proxy_recommendation.recommended_proxy
        );
        if (status.installed?.component_ids?.length) {
          setSelectedInstallIds(status.installed.component_ids);
        }

        // Cargar OptiScaler.ini si existe
        try {
          setIniConfig(await readOptiScalerIni(status.report.target_install_dir));
        } catch {
          setIniConfig(null);
        }

        // Cargar overrides de DLLs A/B de este juego
        try {
          setGameDllOverrides(
            await getGameDllOverrides(status.report.target_install_dir)
          );
        } catch {
          setGameDllOverrides({});
        }

        // Extraer icono del .exe en segundo plano sin bloquear
        const iconUrl = await extractExeIconDataUrl(
          status.report.primary_exe.exe_path
        ).catch(() => null);
        rememberRecentGame(
          status.report.game_root,
          status.report.primary_exe.file_name,
          status.report.primary_exe.exe_path,
          iconUrl,
          status.report.detected_anticheat ?? [],
          {
            target_install_dir: status.report.target_install_dir,
            installed_version: status.installed?.optiscaler_version ?? null,
            installed_preset: status.installed?.preset_name ?? null,
            installed_proxy: status.installed?.proxy_dll ?? null,
            installed_files_count: status.installed?.files_count ?? null,
            has_existing_opti: status.report.has_existing_opti_install,
          }
        );

        pushLog(
          "info",
          `Juego cargado: ${status.report.primary_exe.file_name}`,
          "game_loaded",
          { exe: status.report.primary_exe.file_name }
        );
        setTab("games");
      } catch (e) {
        setGame(null);
        setIniConfig(null);
        pushLog("error", String(e));
        setTab("logs");
      } finally {
        setBusy(null);
      }
    },
    [pushLog, rememberRecentGame]
  );

  useEffect(() => {
    void getAppSettings()
      .then((s) => {
        if (s.language === "en" || s.language === "es") setLang(s.language);
        setHasGithubToken(Boolean(s.github_token && s.github_token.trim()));
        setHasCustomOptiDll(Boolean(s.custom_optiscaler_dll));
        setOptiScalerChannelState(s.optiscaler_channel ?? null);
      })
      .catch(() => {});
    void getVersion().then(setAppVersion).catch(() => {});
    void listIniPresets().then(setIniPresets).catch(() => {});
    void getGlobalIniConfig().then(setGlobalIniConfig).catch(() => {});
    void getLaunchOptions("dxgi.dll")
      .then((res) => setIsLinux(res.is_linux))
      .catch(() => {});
    void listDllVersions().then(setDllVersions).catch(() => {});
    void refreshCatalog().then((view) => {
      if (!view || hasManualSelectionRef.current) return;
      const hasAnyCached = view.cache.components.some((c) => c.is_file_present);
      if (!hasAnyCached) return;
      setSelectedDownloadIds((prev) =>
        prev.filter((id) => !isCachedAndUpToDate(id, view, null))
      );
    });
    void refreshCacheStatus();

    const unlistenLog = listen<{
      level: LogLine["level"];
      message: string;
      code?: string;
      params?: Record<string, unknown>;
    }>("opti-log", (ev) =>
      pushLog(ev.payload.level, ev.payload.message, ev.payload.code, ev.payload.params)
    );
    const unlistenProgress = listen<CacheDownloadProgress>(
      "cache-download-progress",
      (ev) => setActiveProgress(ev.payload)
    );
    const unlistenDrop = getCurrentWebview().onDragDropEvent((ev) => {
      const tp = ev.payload.type;
      if (tp === "enter" || tp === "over") setDragOver(true);
      else if (tp === "leave") setDragOver(false);
      else if (tp === "drop") {
        setDragOver(false);
        const first = ev.payload.paths[0];
        if (first) void loadGame(first);
      }
    });

    return () => {
      void unlistenLog.then((f) => f());
      void unlistenProgress.then((f) => f());
      void unlistenDrop.then((f) => f());
    };
  }, [pushLog, refreshCatalog, refreshCacheStatus, loadGame]);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const { check } = await import("@tauri-apps/plugin-updater");
        const update = await check();
        if (!cancelled && update) {
          setAppUpdate(update);
        }
      } catch {
        // Silencioso si no hay internet, si no hay clave configurada o fuera de Tauri
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const effectiveProxy = game?.installed?.proxy_dll ?? proxy;
  useEffect(() => {
    if (!game) {
      setLaunchOpts(null);
      return;
    }
    let cancelled = false;
    void getLaunchOptions(effectiveProxy)
      .then((opts) => {
        if (!cancelled) setLaunchOpts(opts);
      })
      .catch(() => {
        if (!cancelled) setLaunchOpts(null);
      });
    return () => {
      cancelled = true;
    };
  }, [game, effectiveProxy]);

  useEffect(() => {
    if (tab !== "downloads") {
      prevTabRef.current = tab;
      return;
    }
    if (prevTabRef.current === "downloads" || !catalogView) return;
    prevTabRef.current = "downloads";
    const hasAnyCached = catalogView.cache.components.some(
      (c) => c.is_file_present
    );
    if (!hasAnyCached) return;
    setSelectedDownloadIds((prev) =>
      prev.filter((id) => !isCachedAndUpToDate(id, catalogView, cacheStatus))
    );
  }, [tab, catalogView, cacheStatus]);

  const cacheMap = useMemo(() => {
    const map = new Map<
      string,
      CatalogViewPayload["cache"]["components"][number]
    >();
    catalogView?.cache.components.forEach((c) => map.set(c.component_id, c));
    return map;
  }, [catalogView]);

  const cachedCount = useMemo(
    () =>
      catalogView?.cache.components.filter((c) => c.is_file_present).length ?? 0,
    [catalogView]
  );

  const pendingCount = cacheStatus?.pending.length ?? 0;

  const errorCount = useMemo(
    () => logs.filter((l) => l.level === "error").length,
    [logs]
  );

  const handleToggleLanguage = async (next: Lang) => {
    setLang(next);
    try {
      await setAppLanguage(next);
    } catch {
      /* ignore */
    }
  };

  const handleRemoveRecent = (path: string) => {
    setRecentGames((prev) => {
      const next = prev.filter((g) => g.path.toLowerCase() !== path.toLowerCase());
      saveRecentGames(next);
      return next;
    });
  };

  const handleChangeCover = async (path: string) => {
    const imgPath = await pickImageFile(
      lang === "en" ? "Select game cover image" : "Selecciona una imagen de carátula"
    );
    if (!imgPath) return;
    try {
      const dataUrl = await readImageDataUrl(imgPath);
      setRecentGames((prev) => {
        const next = prev.map((g) =>
          g.path.toLowerCase() === path.toLowerCase()
            ? { ...g, cover_data_url: dataUrl }
            : g
        );
        saveRecentGames(next);
        return next;
      });
    } catch (e) {
      pushLog("error", String(e));
    }
  };

  const handleLaunchGame = async (exePath: string) => {
    try {
      await launchGameExe(exePath);
    } catch (e) {
      pushLog("error", String(e));
    }
  };

  const handleSaveIni = async (cfg: QuickIniConfig) => {
    if (!game) return;
    try {
      await writeOptiScalerIni(game.report.target_install_dir, cfg);
      setIniConfig(cfg);
      setIniSaved(true);
      setTimeout(() => setIniSaved(false), 1800);
    } catch (e) {
      pushLog("error", String(e));
    }
  };

  const handleSaveGlobalIni = async (cfg: QuickIniConfig) => {
    try {
      await saveGlobalIniConfig(cfg);
      setGlobalIniConfig(cfg);
      setGlobalIniSaved(true);
      setTimeout(() => setGlobalIniSaved(false), 1800);
    } catch (e) {
      pushLog("error", String(e));
    }
  };

  const handleChangeOrHotSwapProxy = async (newProxy: string) => {
    if (!game?.installed) {
      setProxy(newProxy);
      return;
    }
    if (newProxy.toLowerCase() === game.installed.proxy_dll.toLowerCase()) {
      return;
    }
    setBusy("install");
    try {
      const updatedSummary = await hotSwapProxyDll(
        game.report.target_install_dir,
        newProxy
      );
      setProxy(updatedSummary.proxy_dll);
      setGame((prev) =>
        prev ? { ...prev, installed: updatedSummary } : prev
      );
      rememberRecentGame(
        game.report.game_root,
        game.report.primary_exe.file_name,
        game.report.primary_exe.exe_path,
        null,
        game.report.detected_anticheat ?? [],
        {
          installed_proxy: updatedSummary.proxy_dll,
          installed_files_count: updatedSummary.files_count,
        }
      );
      setDllNotice(t.dllHotSwappedNotice(updatedSummary.proxy_dll));
      setTimeout(() => setDllNotice(null), 3500);
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleHotSwapDll = async (kind: HotSwapDllKind) => {
    if (!game) return;
    const dllName =
      kind === "proxy"
        ? (game.installed?.proxy_dll ?? proxy)
        : kind === "fsr"
          ? "amd_fidelityfx_upscaler_dx12.dll"
          : kind === "dlss"
            ? "nvngx_dlss.dll"
            : "libxess.dll";
    const picked = await pickDllFile(t.dllPickTitle(dllName));
    if (!picked) return;
    setBusy("import");
    try {
      const swappedName = await hotSwapGameDll(
        game.report.target_install_dir,
        kind,
        picked
      );
      setDllNotice(t.dllHotSwappedNotice(swappedName));
      setTimeout(() => setDllNotice(null), 3500);
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleSaveIniPreset = async (name: string, cfg: QuickIniConfig) => {
    const updated = await saveIniPreset(name, cfg);
    setIniPresets(updated);
  };

  const handleRenameIniPreset = async (id: string, newName: string) => {
    const updated = await renameIniPreset(id, newName);
    setIniPresets(updated);
  };

  const handleDeleteIniPreset = async (id: string) => {
    try {
      const updated = await deleteIniPreset(id);
      setIniPresets(updated);
    } catch (e) {
      pushLog("error", String(e));
    }
  };

  const handleImportDllVersion = async (
    kind: UpscalerDllKind,
    label: string
  ) => {
    const dllName =
      kind === "fsr"
        ? "amd_fidelityfx_upscaler_dx12.dll"
        : kind === "dlss"
          ? "nvngx_dlss.dll"
          : "libxess.dll";
    const picked = await pickDllFile(t.dllPickTitle(dllName));
    if (!picked) return;
    setBusy("import");
    try {
      const added = await importDllVersion(kind, label, picked);
      setDllVersions((prev) => [...prev, added]);
      if (game) {
        const nextOverrides = await applyGameDllOverride(
          game.report.target_install_dir,
          kind,
          added.id
        );
        setGameDllOverrides(nextOverrides);
        setDllNotice(t.dllInjectedNotice(added.label));
        setTimeout(() => setDllNotice(null), 3500);
      }
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleDeleteDllVersion = async (versionId: string) => {
    setBusy("cache");
    try {
      await deleteDllVersion(versionId);
      setDllVersions((prev) => prev.filter((v) => v.id !== versionId));
      if (game) {
        setGameDllOverrides(
          await getGameDllOverrides(game.report.target_install_dir)
        );
      }
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleSelectGameDllOverride = async (
    kind: UpscalerDllKind,
    versionId: string | null
  ) => {
    if (!game) return;
    try {
      const next = await applyGameDllOverride(
        game.report.target_install_dir,
        kind,
        versionId
      );
      setGameDllOverrides(next);
      const found = dllVersions.find((v) => v.id === versionId);
      setDllNotice(
        found ? t.dllInjectedNotice(found.label) : t.dllDefaultGlobal
      );
      setTimeout(() => setDllNotice(null), 3000);
    } catch (e) {
      pushLog("error", String(e));
    }
  };

  const handleAddBenchmarkRuns = (newRuns: BenchmarkRun[]) => {
    setBenchmarkRuns((prev) => {
      const next = [...prev, ...newRuns];
      saveBenchmarks(next);
      return next;
    });
  };

  const handleRenameBenchmarkRun = (id: string, label: string) => {
    setBenchmarkRuns((prev) => {
      const next = prev.map((r) => (r.id === id ? { ...r, label } : r));
      saveBenchmarks(next);
      return next;
    });
  };

  const handleRemoveBenchmarkRun = (id: string) => {
    setBenchmarkRuns((prev) => {
      const next = prev.filter((r) => r.id !== id);
      saveBenchmarks(next);
      return next;
    });
  };

  const handleClearBenchmarks = () => {
    setBenchmarkRuns([]);
    saveBenchmarks([]);
  };

  const handleToggleDownloadId = (id: string) => {
    hasManualSelectionRef.current = true;
    setSelectedDownloadIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  const handleSelectAllDownloads = () => {
    hasManualSelectionRef.current = true;
    const githubIds =
      catalogView?.catalog.components
        .filter((c) => c.source_type !== "local_import")
        .map((c) => c.id) ?? [];
    setSelectedDownloadIds(githubIds);
  };

  const handleClearDownloadSelection = () => {
    hasManualSelectionRef.current = true;
    setSelectedDownloadIds([]);
  };

  const handleSelectRecommendedDownloads = () => {
    hasManualSelectionRef.current = true;
    setSelectedDownloadIds(RECOMMENDED_DOWNLOAD_IDS);
  };

  const runCacheDownload = async (ids: string[]) => {
    const explicitIds = Array.from(new Set(ids));
    if (explicitIds.length === 0) return;
    setBusy("cache");
    setActiveProgress(null);
    let completedAll = false;
    try {
      const res = await updateCache(explicitIds);
      if (res.rate_limit_reset_minutes) {
        setRateLimitMinutes(res.rate_limit_reset_minutes);
      } else {
        setRateLimitMinutes(null);
      }
      if (res.failed === 0) {
        completedAll = true;
      }
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setActiveProgress(null);
      const [freshView, freshStatus] = await Promise.all([
        refreshCatalog(),
        refreshCacheStatus(),
      ]);
      setSelectedDownloadIds((prev) =>
        prev.filter((id) => {
          if (completedAll && explicitIds.includes(id)) return false;
          return !isCachedAndUpToDate(id, freshView, freshStatus);
        })
      );
      setBusy(null);
    }
  };

  const handleSaveGithubToken = async (token: string | null) => {
    setBusy("cache");
    try {
      const active = await setGithubToken(token);
      setHasGithubToken(active);
      setRateLimitMinutes(null);
      await refreshCacheStatus();
    } catch (e) {
      pushLog("error", String(e));
      throw e;
    } finally {
      setBusy(null);
    }
  };

  const handlePickCustomOptiDll = async () => {
    const dll = await pickDllFile(t.pickDllTitle);
    if (!dll) return;
    setBusy("import");
    try {
      await importCustomOptiScalerDll(dll);
      setHasCustomOptiDll(true);
      await refreshCatalog();
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleClearCustomOptiDll = async () => {
    setBusy("cache");
    try {
      await clearCustomOptiScalerDll();
      setHasCustomOptiDll(false);
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleChangeOptiScalerChannel = async (channelId: string) => {
    if (channelId === "__custom_local__") {
      if (!hasCustomOptiDll) {
        await handlePickCustomOptiDll();
      }
      return;
    }
    setBusy("cache");
    try {
      const saved = await setOptiScalerChannel(channelId);
      setOptiScalerChannelState(saved);
      setHasCustomOptiDll(false);
      await refreshCatalog();
      await refreshCacheStatus();
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleDeleteCached = async (id: string) => {
    setBusy("cache");
    try {
      await deleteCachedComponent(id);
      await refreshCatalog();
      await refreshCacheStatus();
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleCleanupCache = async () => {
    setBusy("cache");
    setCleanupNotice(null);
    try {
      const res = await cleanupCache();
      await refreshCatalog();
      const notice =
        res.removed_files > 0 || res.removed_dirs > 0
          ? t.cacheCleanedResult(formatTotalSize(res.freed_bytes), res.removed_files)
          : t.cacheAlreadyClean;
      setCleanupNotice(notice);
      setTimeout(() => setCleanupNotice(null), 5000);
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleImportLocal = async () => {
    const folder = await pickFolder(
      lang === "en"
        ? "Select your local mods folder (e.g. OptiScaler/custom/)"
        : "Selecciona tu carpeta local de mods (ej. OptiScaler/custom/)"
    );
    if (!folder) return;
    setBusy("import");
    try {
      await importLocalModsFolder(folder);
      await refreshCatalog();
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleChangeCacheDir = async () => {
    const folder = await pickFolder(
      lang === "en"
        ? "Select cache / downloads directory"
        : "Selecciona la carpeta donde guardar descargas y caché de OptiDeck"
    );
    if (!folder) return;
    setBusy("cache");
    try {
      await setCacheDirectory(folder);
      await refreshCatalog();
      await refreshCacheStatus();
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleExportPortable = async () => {
    const dest = await pickFolder(
      lang === "en"
        ? "Select destination folder for 'OptiScaler Portable'"
        : "Selecciona la carpeta destino para 'OptiScaler Portable'"
    );
    if (!dest) return;
    setBusy("export");
    setLastExportDir(null);
    try {
      const localCachedIds =
        catalogView?.catalog.components
          .filter(
            (c) =>
              c.source_type === "local_import" &&
              Boolean(cacheMap.get(c.id)?.is_file_present)
          )
          .map((c) => c.id) ?? [];
      const idsToExport = Array.from(
        new Set([...selectedDownloadIds, ...localCachedIds])
      );
      const res = await exportPortablePack(dest, idsToExport, includeSetupBat);
      setLastExportDir(res.pack_dir);
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleOpenExportedDir = async (path: string) => {
    try {
      await openFolderInExplorer(path);
    } catch (e) {
      pushLog("error", String(e));
    }
  };

  const handleOpenExternalUrl = async (url: string) => {
    try {
      await openExternalUrl(url);
    } catch (e) {
      pushLog("error", String(e));
    }
  };

  const handleAddCustomMod = async (input: CustomModInput) => {
    const updatedView = await addCustomMod(input);
    setCatalogView(updatedView);
    void refreshCacheStatus();
  };

  const handleRemoveCustomMod = async (id: string) => {
    setBusy("cache");
    try {
      const updatedView = await removeCustomMod(id);
      setCatalogView(updatedView);
      setSelectedDownloadIds((prev) => prev.filter((x) => x !== id));
      setSelectedInstallIds((prev) => prev.filter((x) => x !== id));
      await refreshCacheStatus();
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleExportCustomMods = async () => {
    const dest = await saveJsonFile(
      lang === "en" ? "Export custom_mods.json" : "Exportar custom_mods.json",
      "custom_mods.json"
    );
    if (!dest) return;
    setBusy("export");
    setCustomModsNotice(null);
    try {
      const count = await exportCustomMods(dest);
      setCustomModsNotice(t.customModsExportedNotice(count));
      setTimeout(() => setCustomModsNotice(null), 5000);
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleImportCustomMods = async () => {
    const src = await pickJsonFile(
      lang === "en" ? "Import custom_mods.json" : "Importar custom_mods.json"
    );
    if (!src) return;
    setBusy("import");
    setCustomModsNotice(null);
    try {
      const res = await importCustomMods(src);
      setCatalogView(res.view);
      setCustomModsNotice(
        t.customModsImportedNotice(
          res.summary.imported,
          res.summary.skipped_duplicates,
          res.summary.skipped_invalid
        )
      );
      setTimeout(() => setCustomModsNotice(null), 6000);
      if (res.summary.imported > 0) {
        void refreshCacheStatus();
      }
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleUpdateAllGames = async () => {
    if (recentGames.length === 0) return;
    setBusy("update_all");
    setUpdateAllSummary(null);
    try {
      const summary = await updateAllGames(recentGames.map((g) => g.path));
      setUpdateAllSummary(summary);
      if (game) {
        await loadGame(game.report.game_root);
      }
    } catch (e) {
      pushLog("error", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleClearGame = () => {
    setGame(null);
    setIniConfig(null);
    setLaunchOpts(null);
  };

  const handlePickGame = async () => {
    const p = await pickGameFolder(t.pickGameFolderTitle);
    if (p) await loadGame(p);
  };

  const handleImportDiscoveredGames = async (discovered: DiscoveredGame[]) => {
    const importedEntries: RecentGame[] = [];

    for (const item of discovered) {
      let coverDataUrl: string | null = null;
      if (item.cover_path) {
        coverDataUrl = await readImageDataUrl(item.cover_path).catch(() => null);
      }

      const status = await getGameStatus(item.install_dir).catch(() => null);
      const exeName = status?.report.primary_exe.file_name ?? `${item.name}.exe`;
      const exePath = status?.report.primary_exe.exe_path;
      const iconUrl =
        !coverDataUrl && exePath
          ? await extractExeIconDataUrl(exePath).catch(() => null)
          : null;

      importedEntries.push({
        path: status?.report.game_root ?? item.install_dir,
        exe_name: exeName,
        exe_path: exePath,
        display_name: item.name,
        source: item.source,
        target_install_dir: status?.report.target_install_dir,
        last_opened: Date.now(),
        cover_data_url: coverDataUrl,
        icon_data_url: iconUrl,
        detected_anticheat: status?.report.detected_anticheat ?? [],
        installed_version: status?.installed?.optiscaler_version ?? null,
        installed_preset: status?.installed?.preset_name ?? null,
        installed_proxy: status?.installed?.proxy_dll ?? null,
        installed_files_count: status?.installed?.files_count ?? null,
        has_existing_opti: status?.report.has_existing_opti_install ?? false,
      });
    }

    if (importedEntries.length > 0) {
      setRecentGames((prev) => {
        const norm = (p: string) =>
          p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
        const existingKeys = new Set(prev.map((g) => norm(g.path)));
        const fresh = importedEntries.filter((g) => !existingKeys.has(norm(g.path)));
        const next = [...fresh, ...prev].slice(0, MAX_RECENT_GAMES);
        saveRecentGames(next);
        return next;
      });
      pushLog(
        "success",
        lang === "en"
          ? `Imported ${importedEntries.length} game(s) from detected libraries.`
          : `Importados ${importedEntries.length} juego(s) desde las bibliotecas detectadas.`
      );
    }
  };

  const handleChangeExe = async () => {
    if (!game) return;
    const chosen = await pickExeFile(t.pickExeTitle, game.report.game_root);
    if (!chosen) return;
    setBusy("scan");
    try {
      await setGameExeOverride(game.report.game_root, chosen);
      await loadGame(game.report.game_root);
    } catch (e) {
      pushLog("error", String(e));
      setBusy(null);
    }
  };

  const handleApplyPreset = (id: string) => {
    setPresetId(id);
    const found = catalogView?.catalog.presets.find((p) => p.id === id);
    if (found) setSelectedInstallIds(found.component_ids);
  };

  const handleToggleInstallId = (id: string) => {
    if (id === "optiscaler") return;
    setPresetId("custom");
    setSelectedInstallIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  const handleInstall = async () => {
    if (!game) return;
    setBusy("install");
    try {
      await installToGame(
        game.report.game_root,
        presetId,
        proxy,
        selectedInstallIds
      );
    } catch {
      /* backend ya registró el error */
    }
    await loadGame(game.report.game_root);
    setBusy(null);
  };

  const handleUninstall = async () => {
    if (!game) return;
    setBusy("uninstall");
    try {
      await uninstallFromGame(game.report.target_install_dir);
    } catch {
      /* backend ya registró el error */
    }
    await loadGame(game.report.game_root);
    setBusy(null);
  };

  const handleCopyLaunch = async (customText?: string) => {
    const stem = effectiveProxy.replace(/\.dll$/i, "") || "dxgi";
    const cmd =
      customText ??
      launchOpts?.steam_command ??
      `WINEDLLOVERRIDES="${stem}=n,b" PROTON_ENABLE_NVAPI=1 PROTON_HIDE_NVIDIA_GPU=0 DXVK_ENABLE_NVAPI=1 %command%`;
    await navigator.clipboard.writeText(cmd);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  const cacheDot = useMemo(() => {
    switch (cacheStatus?.state) {
      case "up_to_date":
        return { label: t.cacheUpToDate, color: "bg-emerald-400" };
      case "update_available":
        return { label: t.cacheUpdates, color: "bg-amber-400 animate-pulse" };
      case "unknown":
        return { label: t.cacheUnknown, color: "bg-zinc-500" };
      default:
        return { label: t.cacheChecking, color: "bg-zinc-600 animate-pulse" };
    }
  }, [cacheStatus, t]);

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#0c0c0f] text-zinc-100 font-sans">
      {/* Sidebar izquierda fija (256px / w-64) */}
      <aside className="flex w-64 shrink-0 flex-col border-r border-zinc-800/80 bg-[#101014]">
        <div className="px-5 pt-6 pb-5 border-b border-zinc-800/60 space-y-4">
          <div className="flex items-center gap-3">
            <OptiLogo className="w-9 h-9 shrink-0" />
            <div className="min-w-0">
              <div className="text-base font-bold tracking-tight text-white leading-none">
                OptiDeck
              </div>
              <div className="mt-1.5 flex items-center gap-1.5 text-xs text-zinc-400">
                <span className={`h-2 w-2 rounded-full ${cacheDot.color}`} />
                <span className="truncate">{cacheDot.label}</span>
              </div>
            </div>
          </div>

          {/* Toggle ES / EN */}
          <div className="flex items-center justify-between rounded-xl border border-zinc-800 bg-[#0c0c0f] p-1 text-xs font-semibold">
            <button
              type="button"
              onClick={() => void handleToggleLanguage("es")}
              className={`flex-1 rounded-lg py-2 text-xs font-semibold transition ${
                lang === "es"
                  ? "bg-cyan-500/20 text-cyan-300"
                  : "text-zinc-500 hover:text-zinc-300"
              }`}
            >
              ES
            </button>
            <button
              type="button"
              onClick={() => void handleToggleLanguage("en")}
              className={`flex-1 rounded-lg py-2 text-xs font-semibold transition ${
                lang === "en"
                  ? "bg-cyan-500/20 text-cyan-300"
                  : "text-zinc-500 hover:text-zinc-300"
              }`}
            >
              EN
            </button>
          </div>
        </div>

        {/* Navegación principal */}
        <nav className="flex-1 px-3.5 py-5 space-y-1.5">
          <button
            type="button"
            onClick={() => {
              if (tab === "games" && game) {
                handleClearGame();
              } else {
                setTab("games");
              }
            }}
            className={`flex w-full items-center justify-between rounded-xl px-4 py-3 text-[15px] font-medium transition ${
              tab === "games"
                ? "bg-cyan-500/15 text-cyan-300 border border-cyan-500/30"
                : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-100 border border-transparent"
            }`}
          >
            <span className="flex items-center gap-3">
              <GamepadIcon className="w-5 h-5 shrink-0" />
              {t.navGames}
            </span>
          </button>

          <button
            type="button"
            onClick={() => setTab("downloads")}
            className={`flex w-full items-center justify-between rounded-xl px-4 py-3 text-[15px] font-medium transition ${
              tab === "downloads"
                ? "bg-cyan-500/15 text-cyan-300 border border-cyan-500/30"
                : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-100 border border-transparent"
            }`}
          >
            <span className="flex items-center gap-3">
              <DownloadIcon className="w-5 h-5 shrink-0" />
              {t.navDownloads}
            </span>
            {pendingCount > 0 ? (
              <span
                title={t.updatesBannerTitle(pendingCount)}
                className="rounded-full border border-amber-400/45 bg-amber-500/20 px-2.5 py-0.5 font-mono text-xs font-bold text-amber-300"
              >
                +{pendingCount}
              </span>
            ) : (
              <span className="rounded-full bg-zinc-800 px-2.5 py-0.5 font-mono text-xs font-semibold text-zinc-300">
                {cachedCount}
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={() => setTab("benchmarks")}
            className={`flex w-full items-center justify-between rounded-xl px-4 py-3 text-[15px] font-medium transition ${
              tab === "benchmarks"
                ? "bg-purple-500/15 text-purple-300 border border-purple-500/35"
                : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-100 border border-transparent"
            }`}
          >
            <span className="flex items-center gap-3">
              <ChartIcon className="w-5 h-5 shrink-0" />
              {t.navBenchmarks}
            </span>
            {benchmarkRuns.length > 0 && (
              <span className="rounded-full bg-purple-500/20 px-2.5 py-0.5 font-mono text-xs font-semibold text-purple-300">
                {benchmarkRuns.length}
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={() => setTab("logs")}
            className={`flex w-full items-center justify-between rounded-xl px-4 py-3 text-[15px] font-medium transition ${
              tab === "logs"
                ? "bg-cyan-500/15 text-cyan-300 border border-cyan-500/30"
                : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-100 border border-transparent"
            }`}
          >
            <span className="flex items-center gap-3">
              <TerminalIcon className="w-5 h-5 shrink-0" />
              {t.navLogs}
            </span>
            {errorCount > 0 ? (
              <span className="rounded-full bg-red-500/20 px-2.5 py-0.5 font-mono text-xs font-bold text-red-300">
                {errorCount}
              </span>
            ) : logs.length > 0 ? (
              <span className="rounded-full bg-zinc-800 px-2.5 py-0.5 font-mono text-xs font-semibold text-zinc-400">
                {logs.length}
              </span>
            ) : null}
          </button>
        </nav>

        {/* Pie del sidebar */}
        <div className="border-t border-zinc-800/70 p-4 space-y-3">
          <button
            type="button"
            title={t.importLocalTip}
            disabled={busy !== null}
            onClick={handleImportLocal}
            className="flex w-full items-center justify-center gap-2 rounded-xl border border-zinc-800 bg-[#141418] px-4 py-2.5 text-sm font-medium text-zinc-200 hover:border-cyan-500/40 hover:text-cyan-300 transition disabled:opacity-50"
          >
            <FolderIcon className="w-4 h-4 shrink-0" />
            {busy === "import" ? t.importing : t.importLocal}
          </button>
          <div className="flex items-center justify-between px-1 text-xs text-zinc-400">
            <button
              type="button"
              disabled={busy !== null}
              onClick={handleChangeCacheDir}
              title={t.changeFolderTip}
              className="hover:text-cyan-300 transition text-left"
            >
              {t.localCache} ✎
            </button>
            <span className="font-mono font-medium text-zinc-200">
              {formatTotalSize(catalogView?.cache.total_bytes)}
            </span>
          </div>
          <div className="flex items-center justify-between px-1">
            <span className="text-[11px] font-mono text-zinc-600">
              v{appVersion}
            </span>
            <button
              type="button"
              title={t.helpGuideTip}
              onClick={() => setWelcomeOpen(true)}
              className="flex h-7 w-7 items-center justify-center rounded-full border border-zinc-800 bg-[#141418] text-xs font-bold text-zinc-300 hover:border-cyan-500/50 hover:text-cyan-300 transition"
            >
              ?
            </button>
          </div>
        </div>
      </aside>

      {/* Área principal */}
      <main className="flex-1 min-w-0 h-full flex flex-col overflow-hidden bg-[#0c0c0f]">
        {appUpdate && (
          <AppUpdateBanner
            lang={lang}
            update={appUpdate}
            onDismiss={() => setAppUpdate(null)}
            onLog={(level, msg) => pushLog(level, msg)}
          />
        )}
        <div className="flex-1 min-h-0 overflow-hidden">
          {tab === "games" && (
          <GamesView
            lang={lang}
            game={game}
            recentGames={recentGames}
            cacheStatus={cacheStatus}
            catalogView={catalogView}
            cacheMap={cacheMap}
            presetId={presetId}
            selectedInstallIds={selectedInstallIds}
            proxy={proxy}
            isLinux={isLinux || Boolean(game?.is_linux) || Boolean(launchOpts?.is_linux)}
            launchOpts={launchOpts}
            copied={copied}
            dragOver={dragOver}
            busy={busy}
            hasCustomOptiDll={hasCustomOptiDll}
            optiScalerChannel={optiScalerChannel}
            iniConfig={iniConfig}
            iniSaved={iniSaved}
            globalIniConfig={globalIniConfig}
            globalIniSaved={globalIniSaved}
            iniPresets={iniPresets}
            dllVersions={dllVersions}
            gameDllOverrides={gameDllOverrides}
            dllNotice={dllNotice}
            updateAllSummary={updateAllSummary}
            onUpdateAllGames={() => void handleUpdateAllGames()}
            onDismissUpdateAllSummary={() => setUpdateAllSummary(null)}
            onPickGame={handlePickGame}
            onOpenScanLibraries={() => setScanModalOpen(true)}
            onOpenGameLog={(title, targetDir) =>
              setLogModalTarget({ title, targetDir })
            }
            onChangeExe={() => void handleChangeExe()}
            onBackToGames={handleClearGame}
            onLoadRecent={(p) => void loadGame(p)}
            onRemoveRecent={handleRemoveRecent}
            onChangeCover={(p) => void handleChangeCover(p)}
            onLaunchGame={(exe) => void handleLaunchGame(exe)}
            onChangeProxy={(p) => void handleChangeOrHotSwapProxy(p)}
            onApplyPreset={handleApplyPreset}
            onToggleInstallId={handleToggleInstallId}
            onInstall={() => void handleInstall()}
            onUninstall={() => void handleUninstall()}
            onCopyLaunch={(txt) => void handleCopyLaunch(txt)}
            onGoToDownloads={() => setTab("downloads")}
            onSaveIni={(cfg) => void handleSaveIni(cfg)}
            onSaveGlobalIni={(cfg) => void handleSaveGlobalIni(cfg)}
            onSaveIniPreset={handleSaveIniPreset}
            onRenameIniPreset={handleRenameIniPreset}
            onDeleteIniPreset={handleDeleteIniPreset}
            onImportDllVersion={handleImportDllVersion}
            onDeleteDllVersion={handleDeleteDllVersion}
            onSelectGameDllOverride={handleSelectGameDllOverride}
            onHotSwapDll={(kind) => void handleHotSwapDll(kind)}
          />
        )}

        {tab === "benchmarks" && (
          <BenchmarksView
            lang={lang}
            runs={benchmarkRuns}
            onAddRuns={handleAddBenchmarkRuns}
            onRenameRun={handleRenameBenchmarkRun}
            onRemoveRun={handleRemoveBenchmarkRun}
            onClearAll={handleClearBenchmarks}
          />
        )}

        {tab === "downloads" && (
          <DownloadsView
            lang={lang}
            catalogView={catalogView}
            cacheStatus={cacheStatus}
            cacheMap={cacheMap}
            selectedDownloadIds={selectedDownloadIds}
            activeProgress={activeProgress}
            busy={busy}
            includeSetupBat={includeSetupBat}
            lastExportDir={lastExportDir}
            rateLimitMinutes={rateLimitMinutes}
            hasGithubToken={hasGithubToken}
            hasCustomOptiDll={hasCustomOptiDll}
            optiScalerChannel={optiScalerChannel}
            onToggleDownloadId={handleToggleDownloadId}
            onSelectAll={handleSelectAllDownloads}
            onClearSelection={handleClearDownloadSelection}
            onSelectRecommended={handleSelectRecommendedDownloads}
            onDownloadSelected={() => void runCacheDownload(selectedDownloadIds)}
            onDownloadSingle={(id) => void runCacheDownload([id])}
            onDeleteCached={(id) => void handleDeleteCached(id)}
            onCleanupCache={() => void handleCleanupCache()}
            cleanupNotice={cleanupNotice}
            onImportLocal={() => void handleImportLocal()}
            onChangeCacheDir={() => void handleChangeCacheDir()}
            onSaveGithubToken={handleSaveGithubToken}
            onPickCustomOptiDll={() => void handlePickCustomOptiDll()}
            onClearCustomOptiDll={() => void handleClearCustomOptiDll()}
            onChangeOptiScalerChannel={(ch) => void handleChangeOptiScalerChannel(ch)}
            onToggleSetupBat={setIncludeSetupBat}
            onExportPortable={() => void handleExportPortable()}
            onOpenExportedDir={(p) => void handleOpenExportedDir(p)}
            onOpenExternalUrl={(url) => void handleOpenExternalUrl(url)}
            onAddCustomMod={handleAddCustomMod}
            onRemoveCustomMod={(id) => void handleRemoveCustomMod(id)}
            customModsNotice={customModsNotice}
            onExportCustomMods={() => void handleExportCustomMods()}
            onImportCustomMods={() => void handleImportCustomMods()}
          />
        )}

          {tab === "logs" && (
            <LogView lang={lang} logs={logs} onClear={() => setLogs([])} />
          )}
        </div>
      </main>

      {scanModalOpen && (
        <ScanLibrariesModal
          lang={lang}
          existingPaths={recentGames.map((g) => g.path)}
          onClose={() => setScanModalOpen(false)}
          onImport={handleImportDiscoveredGames}
        />
      )}

      {logModalTarget && (
        <OptiScalerLogModal
          lang={lang}
          gameTitle={logModalTarget.title}
          targetDir={logModalTarget.targetDir}
          onClose={() => setLogModalTarget(null)}
        />
      )}

      {welcomeOpen && (
        <WelcomeModal
          lang={lang}
          initialDontShow={welcomeDismissed}
          onClose={(dontShowAgain) => {
            setWelcomeOpen(false);
            setWelcomeDismissed(dontShowAgain);
            try {
              if (dontShowAgain) {
                localStorage.setItem(WELCOME_DISMISSED_KEY, "1");
              } else {
                localStorage.setItem(WELCOME_DISMISSED_KEY, "0");
              }
            } catch {
              /* ignore */
            }
          }}
        />
      )}
    </div>
  );
}
