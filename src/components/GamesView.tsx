import { useMemo, useState } from "react";
import { getPresetName, STRINGS, type Lang } from "../i18n";
import { detectModConflicts } from "../lib/conflicts";
import {
  FileTextIcon,
  FolderIcon,
  GamepadIcon,
  ImageIcon,
  PlayIcon,
  ScanRadarIcon,
  SearchIcon,
  TrashIcon,
} from "./Icons";
import type {
  CacheStatus,
  CatalogViewPayload,
  ComponentCategory,
  ComponentSource,
  GameStatus,
  IniPreset,
  LaunchOptionsPayload,
  QuickIniConfig,
  RecentGame,
  StoredDllVersion,
  UpdateAllGamesSummary,
  UpscalerDllKind,
} from "../types/catalog";

interface GamesViewProps {
  lang: Lang;
  game: GameStatus | null;
  recentGames: RecentGame[];
  cacheStatus: CacheStatus | null;
  catalogView: CatalogViewPayload | null;
  cacheMap: Map<string, CatalogViewPayload["cache"]["components"][number]>;
  presetId: string;
  selectedInstallIds: string[];
  proxy: string;
  launchOpts: LaunchOptionsPayload | null;
  copied: boolean;
  dragOver: boolean;
  busy: string | null;
  hasCustomOptiDll: boolean;
  optiScalerChannel: string | null;
  iniConfig: QuickIniConfig | null;
  iniSaved: boolean;
  iniPresets: IniPreset[];
  dllVersions: StoredDllVersion[];
  gameDllOverrides: Record<string, string>;
  dllNotice: string | null;
  updateAllSummary: UpdateAllGamesSummary | null;
  onUpdateAllGames: () => void;
  onDismissUpdateAllSummary: () => void;
  onPickGame: () => void;
  onOpenScanLibraries: () => void;
  onOpenGameLog: (title: string, targetDir: string) => void;
  onChangeExe: () => void;
  onBackToGames: () => void;
  onLoadRecent: (path: string) => void;
  onRemoveRecent: (path: string) => void;
  onChangeCover: (path: string) => void;
  onLaunchGame: (exePath: string) => void;
  onChangeProxy: (proxy: string) => void;
  onApplyPreset: (presetId: string) => void;
  onToggleInstallId: (id: string) => void;
  onInstall: () => void;
  onUninstall: () => void;
  onCopyLaunch: () => void;
  onGoToDownloads: () => void;
  onSaveIni: (cfg: QuickIniConfig) => void;
  onSaveIniPreset: (name: string, cfg: QuickIniConfig) => Promise<void>;
  onRenameIniPreset: (id: string, newName: string) => Promise<void>;
  onDeleteIniPreset: (id: string) => Promise<void>;
  onImportDllVersion: (kind: UpscalerDllKind, label: string) => Promise<void>;
  onDeleteDllVersion: (versionId: string) => Promise<void>;
  onSelectGameDllOverride: (
    kind: UpscalerDllKind,
    versionId: string | null
  ) => Promise<void>;
}

const CAT_BADGE: Record<ComponentCategory, string> = {
  upscaler_core: "Core",
  frame_generation: "Frame Gen",
  xess_library: "Upscaler",
  dlss_and_mods: "Plugin / Mod",
};

const MENU_KEYS = [
  { label: "Insert (0x2D)", value: "0x2D" },
  { label: "Home (0x24)", value: "0x24" },
  { label: "End (0x23)", value: "0x23" },
  { label: "F1 (0x70)", value: "0x70" },
  { label: "F2 (0x71)", value: "0x71" },
  { label: "F11 (0x7A)", value: "0x7A" },
  { label: "F12 (0x7B)", value: "0x7B" },
];

const UPSCALER_DLL_SLOTS: Array<{
  kind: UpscalerDllKind;
  title: string;
  dllName: string;
}> = [
  {
    kind: "fsr",
    title: "AMD FSR",
    dllName: "amd_fidelityfx_upscaler_dx12.dll",
  },
  {
    kind: "dlss",
    title: "NVIDIA DLSS",
    dllName: "nvngx_dlss.dll",
  },
  {
    kind: "xess",
    title: "Intel XeSS",
    dllName: "libxess.dll",
  },
];

function formatMb(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "0 MB";
  const mb = bytes / (1024 * 1024);
  return mb < 0.1 ? `${Math.round(bytes / 1024)} KB` : `${mb.toFixed(1)} MB`;
}

function cleanDisplayTitle(exeName: string): string {
  return exeName.replace(/\.exe$/i, "");
}

function getShortPath(fullPath: string): string {
  const parts = fullPath.replace(/\\/g, "/").split("/").filter(Boolean);
  if (parts.length <= 2) return fullPath;
  return `…/${parts.slice(-2).join("/")}`;
}

function formatCardDate(ts: number, lang: Lang): string {
  if (!ts) return "";
  try {
    return new Date(ts).toLocaleDateString(lang === "es" ? "es-ES" : "en-US", {
      month: "short",
      day: "numeric",
    });
  } catch {
    return "";
  }
}

export function GamesView({
  lang,
  game,
  recentGames,
  cacheStatus,
  catalogView,
  cacheMap,
  presetId,
  selectedInstallIds,
  proxy,
  launchOpts,
  copied,
  dragOver,
  busy,
  hasCustomOptiDll,
  optiScalerChannel,
  iniConfig,
  iniSaved,
  iniPresets,
  dllVersions,
  gameDllOverrides,
  dllNotice,
  updateAllSummary,
  onUpdateAllGames,
  onDismissUpdateAllSummary,
  onPickGame,
  onOpenScanLibraries,
  onOpenGameLog,
  onChangeExe,
  onBackToGames,
  onLoadRecent,
  onRemoveRecent,
  onChangeCover,
  onLaunchGame,
  onChangeProxy,
  onApplyPreset,
  onToggleInstallId,
  onInstall,
  onUninstall,
  onCopyLaunch,
  onGoToDownloads,
  onSaveIni,
  onSaveIniPreset,
  onRenameIniPreset,
  onDeleteIniPreset,
  onImportDllVersion,
  onDeleteDllVersion,
  onSelectGameDllOverride,
}: GamesViewProps) {
  const t = STRINGS[lang];
  const [search, setSearch] = useState("");
  const [iniDraft, setIniDraft] = useState<QuickIniConfig | null>(null);
  const [iniOpen, setIniOpen] = useState(false);
  const [newPresetName, setNewPresetName] = useState("");
  const [presetError, setPresetError] = useState<string | null>(null);
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const [dllPanelOpen, setDllPanelOpen] = useState(false);
  const [addingDllKind, setAddingDllKind] = useState<UpscalerDllKind | null>(null);
  const [newDllLabel, setNewDllLabel] = useState("");

  const effectiveIni = iniDraft ?? iniConfig;

  const modConflictWarning = useMemo(
    () =>
      detectModConflicts({
        hasCustomOptiDll,
        optiScalerChannel,
        selectedInstallIds,
        catalogView,
      }),
    [hasCustomOptiDll, optiScalerChannel, selectedInstallIds, catalogView]
  );

  const activeDllOverrideCount = Object.keys(gameDllOverrides).length;

  const presets = catalogView?.catalog.presets ?? [];
  const allComponents = catalogView?.catalog.components ?? [];
  const installed = game?.installed ?? null;
  const effectiveProxy = installed?.proxy_dll ?? proxy;
  const wineOverrideCommand =
    launchOpts?.command ??
    `WINEDLLOVERRIDES="${effectiveProxy.replace(/\.dll$/i, "") || "dxgi"}=n,b" %command%`;
  const detectedAntiCheat = game?.report.detected_anticheat ?? [];
  const conflicts = game?.report.proxy_recommendation.conflicting_proxies ?? [];
  const pendingUpdatesCount = cacheStatus?.pending.length ?? 0;

  const filteredGames = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return recentGames;
    return recentGames.filter(
      (g) =>
        (g.display_name ?? "").toLowerCase().includes(q) ||
        g.exe_name.toLowerCase().includes(q) ||
        g.path.toLowerCase().includes(q) ||
        (g.source ?? "").toLowerCase().includes(q)
    );
  }, [recentGames, search]);

  const cachedComponents: ComponentSource[] = allComponents.filter((c) =>
    Boolean(cacheMap.get(c.id)?.is_file_present)
  );
  const missingSelectedCount = selectedInstallIds.filter(
    (id) => !cacheMap.get(id)?.is_file_present
  ).length;
  const readySelectedIds = selectedInstallIds.filter((id) =>
    Boolean(cacheMap.get(id)?.is_file_present)
  );
  const copyBytes = readySelectedIds.reduce((sum, id) => {
    const entry = cacheMap.get(id);
    return sum + (entry?.size_bytes ?? 0);
  }, 0);

  const updatesBanner =
    cacheStatus?.state === "update_available" && pendingUpdatesCount > 0 ? (
      <div className="flex items-center justify-between gap-4 rounded-2xl border border-amber-500/35 bg-gradient-to-r from-amber-500/15 via-cyan-500/10 to-transparent px-5 py-3">
        <div className="flex items-center gap-3 text-sm">
          <span className="h-2.5 w-2.5 shrink-0 rounded-full bg-amber-400 animate-pulse" />
          <span className="font-semibold text-amber-200">
            {t.updatesBannerTitle(pendingUpdatesCount)}
          </span>
        </div>
        <button
          type="button"
          onClick={onGoToDownloads}
          className="shrink-0 rounded-xl bg-amber-400/20 border border-amber-400/45 px-4 py-1.5 text-xs font-bold text-amber-200 hover:bg-amber-400/30 transition"
        >
          {t.updatesBannerAction}
        </button>
      </div>
    ) : null;

  // =========================================================================
  // VISTA BIBLIOTECA ESTILO HEROIC GAMES LAUNCHER
  // =========================================================================
  if (!game) {
    return (
      <div className="flex h-full flex-col overflow-y-auto px-8 py-7 space-y-6">
        {updatesBanner}

        {/* Encabezado */}
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div>
            <h2 className="text-2xl font-bold tracking-tight text-white">
              {t.gamesTitle}
            </h2>
            <p className="text-sm text-zinc-400 mt-1">{t.gamesSubtitle}</p>
          </div>
        </div>

        {/* Barra de búsqueda + contador + botón + AGREGAR JUEGO */}
        <div className="flex flex-wrap items-center gap-3.5">
          <div className="relative flex-1 min-w-[240px]">
            <SearchIcon className="pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 w-4 h-4 text-zinc-500" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t.searchGamesPlaceholder}
              className="h-11 w-full rounded-xl border border-zinc-800 bg-[#141418] pl-11 pr-4 text-sm text-zinc-100 placeholder:text-zinc-500 outline-none focus:border-cyan-500/60 transition"
            />
          </div>

          <span className="rounded-xl border border-zinc-800 bg-[#141418] px-4 py-2.5 text-xs font-semibold text-zinc-300">
            {t.gamesCount(recentGames.length)}
          </span>

          {recentGames.length > 0 && (
            <button
              type="button"
              title={t.updateAllGamesTip}
              onClick={onUpdateAllGames}
              disabled={busy !== null}
              className="rounded-xl border border-cyan-500/40 bg-cyan-500/10 px-4 py-2.5 text-sm font-semibold text-cyan-300 hover:border-cyan-400/70 hover:bg-cyan-500/20 transition disabled:opacity-50"
            >
              {busy === "update_all" ? t.updatingAllGames : t.updateAllGamesBtn}
            </button>
          )}

          <button
            type="button"
            title={t.scanLibrariesTip}
            onClick={onOpenScanLibraries}
            disabled={busy !== null}
            className="inline-flex items-center gap-2 rounded-xl border border-zinc-700/90 bg-[#141418] px-4 py-2.5 text-sm font-semibold text-zinc-200 hover:border-cyan-500/55 hover:text-cyan-300 transition disabled:opacity-50"
          >
            <ScanRadarIcon className="w-4 h-4" />
            {t.scanLibrariesBtn}
          </button>

          <button
            type="button"
            onClick={onPickGame}
            disabled={busy !== null}
            className="rounded-xl bg-gradient-to-r from-sky-500 to-cyan-400 px-5 py-2.5 text-sm font-semibold text-zinc-950 shadow-md shadow-cyan-500/20 hover:brightness-110 transition disabled:opacity-50"
          >
            {busy === "scan" ? t.dropScanning : t.addGameBtn}
          </button>
        </div>

        {/* Resumen de actualización masiva */}
        {updateAllSummary && (
          <div
            className={`rounded-2xl border px-5 py-3.5 space-y-2 ${
              updateAllSummary.failed > 0
                ? "border-amber-500/40 bg-amber-500/10 text-amber-100"
                : "border-emerald-500/35 bg-emerald-500/10 text-emerald-100"
            }`}
          >
            <div className="flex items-center justify-between gap-3">
              <div className="text-sm font-semibold">
                {t.updateAllSummary(
                  updateAllSummary.updated,
                  updateAllSummary.skipped,
                  updateAllSummary.failed
                )}
              </div>
              <button
                type="button"
                onClick={onDismissUpdateAllSummary}
                className="rounded-lg px-2 py-0.5 text-sm text-zinc-300 hover:bg-zinc-800/70 hover:text-white transition"
              >
                ×
              </button>
            </div>
            {updateAllSummary.results.some((r) => r.status === "failed") && (
              <ul className="space-y-1 text-xs text-amber-200/90 font-mono">
                {updateAllSummary.results
                  .filter((r) => r.status === "failed")
                  .map((r) => (
                    <li key={r.game_root}>
                      • {r.game_name}: {r.detail}
                    </li>
                  ))}
              </ul>
            )}
          </div>
        )}

        {/* Grid de carátulas verticales 2:3 estilo Svalen o Dropzone inicial */}
        {recentGames.length === 0 ? (
          <button
            type="button"
            onClick={onPickGame}
            disabled={busy !== null}
            className={`flex h-64 w-full flex-col items-center justify-center gap-3 rounded-3xl border-2 border-dashed bg-[#141418] transition ${
              dragOver
                ? "border-cyan-400 bg-cyan-500/10"
                : "border-zinc-800 hover:border-cyan-500/45"
            }`}
          >
            <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-zinc-900 border border-zinc-800 text-cyan-400">
              <FolderIcon className="w-7 h-7" />
            </div>
            <div className="text-base font-semibold text-zinc-100">
              {busy === "scan" ? t.dropScanning : t.dropPrompt}
            </div>
            <div className="text-sm text-zinc-500">{t.dropSub}</div>
          </button>
        ) : filteredGames.length === 0 ? (
          <div className="rounded-2xl border border-zinc-800 bg-[#141418] p-10 text-center text-sm text-zinc-400">
            {t.noSearchMatches}
          </div>
        ) : (
          <div
            className={`grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-6 rounded-2xl transition ${
              dragOver ? "ring-2 ring-cyan-400/70 p-2 bg-cyan-500/5" : ""
            }`}
          >
            {filteredGames.map((rg) => {
              const title = rg.display_name || cleanDisplayTitle(rg.exe_name);
              const isInstalled = Boolean(rg.installed_version);
              const statusDotClass = isInstalled
                ? "bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.85)]"
                : rg.has_existing_opti
                  ? "bg-amber-400 shadow-[0_0_8px_rgba(251,191,36,0.75)]"
                  : "bg-sky-400/90";
              const statusLabel = isInstalled
                ? rg.installed_version || t.cardBadgeActive
                : rg.has_existing_opti
                  ? t.cardBadgeDetected
                  : t.cardBadgeReady;
              const microLeft = isInstalled
                ? rg.installed_preset || t.cardBadgeActive
                : rg.has_existing_opti
                  ? t.statusPrev
                  : t.cardDefaultPreset;
              const microRight =
                rg.installed_proxy ||
                (rg.installed_files_count
                  ? `${rg.installed_files_count} files`
                  : t.cardNoProxy);
              const subtitleMeta = rg.source
                ? `${rg.source} · ${getShortPath(rg.path)}`
                : rg.last_opened
                  ? `${t.cardLastOpened(formatCardDate(rg.last_opened, lang))} · ${getShortPath(rg.path)}`
                  : getShortPath(rg.path);

              return (
                <div key={rg.path} className="group flex flex-col">
                  {/* Tarjeta vertical 2:3 con glassmorphism, badge superior y micro-info inferior */}
                  <div
                    onClick={() => onLoadRecent(rg.path)}
                    className="relative aspect-[2/3] w-full cursor-pointer overflow-hidden rounded-2xl border border-white/10 bg-[#14141a]/90 shadow-lg shadow-black/45 backdrop-blur-sm transition-all duration-300 group-hover:-translate-y-1 group-hover:border-cyan-400/50 group-hover:shadow-xl group-hover:shadow-cyan-500/10"
                  >
                    {rg.cover_data_url ? (
                      <img
                        src={rg.cover_data_url}
                        alt={title}
                        className="h-full w-full object-cover transition-transform duration-500 group-hover:scale-105"
                      />
                    ) : (
                      <div className="relative flex h-full w-full flex-col items-center justify-center gap-3.5 bg-gradient-to-br from-[#181c28] via-[#12131a] to-[#0b0c10] p-5 text-center">
                        <div className="pointer-events-none absolute inset-0 bg-[radial-gradient(circle_at_50%_30%,rgba(34,211,238,0.12),transparent_65%)]" />
                        {rg.icon_data_url ? (
                          <img
                            src={rg.icon_data_url}
                            alt=""
                            className="relative h-14 w-14 rounded-2xl shadow-xl ring-1 ring-white/10"
                          />
                        ) : (
                          <div className="relative flex h-14 w-14 items-center justify-center rounded-2xl border border-white/10 bg-zinc-900/90 text-cyan-400 shadow-inner">
                            <GamepadIcon className="w-7 h-7" />
                          </div>
                        )}
                        <div className="relative line-clamp-3 text-sm font-bold tracking-tight text-zinc-200/95 leading-snug">
                          {title}
                        </div>
                      </div>
                    )}

                    {/* Badge / Pill translúcido superior derecho */}
                    <div className="pointer-events-none absolute right-2.5 top-2.5 z-10 inline-flex max-w-[75%] items-center gap-1.5 rounded-full border border-white/15 bg-zinc-950/70 px-2.5 py-1 text-[11px] font-semibold text-zinc-100 shadow-sm backdrop-blur-md">
                      <span
                        className={`h-1.5 w-1.5 shrink-0 rounded-full ${statusDotClass}`}
                      />
                      <span className="truncate">{statusLabel}</span>
                    </div>

                    {/* Acciones rápidas en hover (esquina superior izquierda) */}
                    <div className="absolute left-2.5 top-2.5 z-20 flex flex-col gap-1.5 opacity-0 transition-opacity duration-200 group-hover:opacity-100">
                      <button
                        type="button"
                        title={t.changeCover}
                        onClick={(e) => {
                          e.stopPropagation();
                          onChangeCover(rg.path);
                        }}
                        className="flex h-7 w-7 items-center justify-center rounded-full border border-white/15 bg-zinc-950/80 text-zinc-200 backdrop-blur-md hover:border-cyan-400/60 hover:text-cyan-300 transition"
                      >
                        <ImageIcon className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        title={t.viewLogTip}
                        onClick={(e) => {
                          e.stopPropagation();
                          onOpenGameLog(title, rg.target_install_dir || rg.path);
                        }}
                        className="flex h-7 w-7 items-center justify-center rounded-full border border-white/15 bg-zinc-950/80 text-zinc-200 backdrop-blur-md hover:border-cyan-400/60 hover:text-cyan-300 transition"
                      >
                        <FileTextIcon className="w-3.5 h-3.5" />
                      </button>
                      {rg.exe_path && (
                        <button
                          type="button"
                          title={t.launchGame}
                          onClick={(e) => {
                            e.stopPropagation();
                            onLaunchGame(rg.exe_path!);
                          }}
                          className="flex h-7 w-7 items-center justify-center rounded-full border border-cyan-400/40 bg-cyan-500/90 text-zinc-950 shadow-sm hover:brightness-110 transition"
                        >
                          <PlayIcon className="w-3.5 h-3.5 ml-0.5" />
                        </button>
                      )}
                      <button
                        type="button"
                        title={t.removeRecent}
                        onClick={(e) => {
                          e.stopPropagation();
                          onRemoveRecent(rg.path);
                        }}
                        className="flex h-7 w-7 items-center justify-center rounded-full border border-white/15 bg-zinc-950/80 text-sm leading-none text-zinc-300 backdrop-blur-md hover:border-red-400/60 hover:bg-red-500/25 hover:text-red-200 transition"
                      >
                        ×
                      </button>
                    </div>

                    {/* Badge de Anti-Cheat si existe */}
                    {rg.detected_anticheat && rg.detected_anticheat.length > 0 && (
                      <div
                        title={t.antiCheatWarningTitle(
                          rg.detected_anticheat.join(", ")
                        )}
                        className="absolute bottom-9 left-2.5 z-10 inline-flex items-center gap-1 rounded-md border border-amber-400/50 bg-amber-950/85 px-2 py-0.5 text-[10px] font-semibold text-amber-200 shadow-sm backdrop-blur-md"
                      >
                        <span>⚠</span>
                        <span>{t.antiCheatBadge}</span>
                      </div>
                    )}

                    {/* Degradado oscuro inferior con micro-información en una sola línea */}
                    <div className="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/95 via-black/65 to-transparent px-3 pb-2.5 pt-10">
                      <div className="flex items-center justify-between gap-2 text-[11px] leading-none">
                        <span className="truncate font-medium text-zinc-200/95">
                          {microLeft}
                        </span>
                        <span
                          className={`shrink-0 font-mono font-semibold ${
                            isInstalled ? "text-emerald-400" : "text-zinc-400"
                          }`}
                        >
                          {microRight}
                        </span>
                      </div>
                    </div>
                  </div>

                  {/* Título en negrita y metadatos discretos DEBAJO de la carátula */}
                  <div
                    onClick={() => onLoadRecent(rg.path)}
                    className="mt-2.5 cursor-pointer px-0.5"
                  >
                    <div
                      title={title}
                      className="truncate text-sm font-bold text-zinc-100 group-hover:text-white transition"
                    >
                      {title}
                    </div>
                    <div
                      title={rg.path}
                      className="mt-0.5 truncate text-xs text-zinc-500"
                    >
                      {subtitleMeta}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    );
  }

  // =========================================================================
  // VISTA CONFIGURACIÓN DE JUEGO SELECCIONADO
  // =========================================================================
  return (
    <div className="flex h-full flex-col">
      <div className="flex-1 overflow-y-auto px-8 py-7 space-y-6">
        {/* Botón ← Volver a la biblioteca prominente arriba a la izquierda */}
        <div className="flex items-center justify-between gap-4">
          <button
            type="button"
            onClick={onBackToGames}
            disabled={busy !== null}
            className="inline-flex items-center gap-2 rounded-xl border border-zinc-700/90 bg-[#141418] px-5 py-2.5 text-sm font-semibold text-zinc-100 hover:border-cyan-500/50 hover:text-cyan-300 transition disabled:opacity-50"
          >
            {t.backToGames}
          </button>
        </div>

        {updatesBanner}

        {/* Tarjeta Hero del juego */}
        <section
          className={`rounded-2xl border bg-gradient-to-br from-[#141418] to-[#111116] p-6 transition ${
            dragOver ? "border-cyan-400" : "border-zinc-800/90"
          }`}
        >
          <div className="flex flex-wrap items-start justify-between gap-4">
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-3">
                <h2 className="truncate text-2xl font-bold tracking-tight text-white">
                  {game.report.primary_exe.file_name}
                </h2>
                {installed ? (
                  <span className="rounded-full border border-cyan-500/35 bg-cyan-500/15 px-3 py-1 text-xs font-semibold text-cyan-300">
                    {t.statusInstalled(installed.optiscaler_version ?? "")}
                  </span>
                ) : game.report.has_existing_opti_install ? (
                  <span className="rounded-full border border-amber-500/35 bg-amber-500/15 px-3 py-1 text-xs font-semibold text-amber-300">
                    {t.statusPrev}
                  </span>
                ) : (
                  <span className="rounded-full border border-emerald-500/35 bg-emerald-500/15 px-3 py-1 text-xs font-semibold text-emerald-300">
                    {t.statusClean}
                  </span>
                )}
                {game.report.detected_files.reshade_detected && (
                  <span className="rounded-full border border-zinc-700 bg-zinc-900 px-3 py-1 text-xs text-zinc-300">
                    {t.reshadeDetected}
                  </span>
                )}
                {hasCustomOptiDll && (
                  <span className="rounded-full border border-cyan-500/40 bg-cyan-500/15 px-3 py-1 text-xs font-semibold text-cyan-300">
                    ⚙ {t.customOptiBadge}
                  </span>
                )}
                {game.custom_exe_selected && (
                  <span className="rounded-full border border-purple-500/40 bg-purple-500/15 px-3 py-1 text-xs font-semibold text-purple-200">
                    {t.customExeBadge}
                  </span>
                )}
              </div>
              <p
                title={game.report.target_install_dir}
                className="mt-1.5 truncate font-mono text-xs text-zinc-500"
              >
                <span className="font-sans text-zinc-400 mr-1.5">
                  {t.dllInstallFolderLabel}
                </span>
                {game.report.target_install_dir}
              </p>
            </div>

            <div className="flex shrink-0 flex-wrap items-center gap-2.5">
              <button
                type="button"
                onClick={() => onLaunchGame(game.report.primary_exe.exe_path)}
                disabled={busy !== null}
                className="rounded-xl bg-gradient-to-r from-sky-500 to-cyan-400 px-5 py-2.5 text-sm font-semibold text-zinc-950 shadow-sm shadow-cyan-500/20 hover:brightness-110 transition disabled:opacity-50"
              >
                ▶ {t.launchGame}
              </button>
              <button
                type="button"
                title={t.viewLogTip}
                onClick={() =>
                  onOpenGameLog(
                    cleanDisplayTitle(game.report.primary_exe.file_name),
                    game.report.target_install_dir
                  )
                }
                disabled={busy !== null}
                className="inline-flex items-center gap-1.5 rounded-xl border border-zinc-700 bg-[#0c0c0f] px-4 py-2.5 text-sm font-semibold text-zinc-200 hover:border-cyan-500/40 hover:text-cyan-300 transition disabled:opacity-50"
              >
                <FileTextIcon className="w-4 h-4" />
                {t.viewLogBtn}
              </button>
              <button
                type="button"
                title={t.changeExeTip}
                onClick={onChangeExe}
                disabled={busy !== null}
                className="rounded-xl border border-zinc-700 bg-[#0c0c0f] px-4 py-2.5 text-sm font-semibold text-zinc-200 hover:border-cyan-500/40 hover:text-cyan-300 transition disabled:opacity-50"
              >
                {t.changeExe}
              </button>
              <button
                type="button"
                onClick={onPickGame}
                disabled={busy !== null}
                className="rounded-xl border border-zinc-700 bg-[#0c0c0f] px-5 py-2.5 text-sm font-semibold text-zinc-200 hover:border-cyan-500/40 hover:text-cyan-300 transition disabled:opacity-50"
              >
                {t.changeGame}
              </button>
            </div>
          </div>

          {/* Advertencia de Anti-Cheat detectado */}
          {detectedAntiCheat.length > 0 && (
            <div className="mt-5 flex items-start gap-3 rounded-xl border border-amber-500/45 bg-amber-500/10 px-4 py-3 text-amber-100">
              <span className="mt-0.5 text-base leading-none text-amber-300 shrink-0">
                ⚠
              </span>
              <div className="min-w-0 space-y-0.5">
                <div className="text-sm font-semibold text-amber-200">
                  {t.antiCheatWarningTitle(detectedAntiCheat.join(", "))}
                </div>
                <p className="text-xs leading-relaxed text-amber-200/85">
                  {t.antiCheatWarningBody}
                </p>
              </div>
            </div>
          )}

          {/* Controles Proxy DLL + Presets rápidos */}
          <div className="mt-5 grid grid-cols-1 gap-5 border-t border-zinc-800/70 pt-5 sm:grid-cols-2">
            <label className="flex flex-col gap-2 text-xs font-semibold uppercase tracking-wider text-zinc-400">
              {t.proxyDll}
              <select
                value={effectiveProxy}
                disabled={!!installed || busy !== null}
                onChange={(e) => onChangeProxy(e.target.value)}
                className="h-11 rounded-xl border border-zinc-700/80 bg-[#0c0c0f] px-3.5 text-sm text-zinc-100 outline-none focus:border-cyan-500/60 disabled:opacity-50"
              >
                {game.all_proxies.map((p) => (
                  <option key={p} value={p}>
                    {p}
                    {p === game.report.proxy_recommendation.recommended_proxy
                      ? ` (${t.recommended})`
                      : conflicts.includes(p)
                        ? ` (${t.inUse})`
                        : ""}
                  </option>
                ))}
              </select>
            </label>

            <div className="flex flex-col gap-2">
              <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                {t.quickPreset}
              </span>
              <div className="flex items-center gap-2">
                {presets.map((p) => {
                  const active = presetId === p.id;
                  return (
                    <button
                      key={p.id}
                      type="button"
                      disabled={!!installed || busy !== null}
                      onClick={() => onApplyPreset(p.id)}
                      className={`h-11 flex-1 rounded-xl border px-3 text-sm font-semibold transition disabled:opacity-50 ${
                        active
                          ? "border-cyan-400/55 bg-cyan-500/15 text-cyan-300"
                          : "border-zinc-800 bg-[#0c0c0f] text-zinc-400 hover:text-zinc-100"
                      }`}
                    >
                      {getPresetName(lang, p.id, p.name)}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>

          {/* Botón de 1 clic para copiar WINEDLLOVERRIDES */}
          <div className="mt-5 flex items-center justify-between gap-3 rounded-xl border border-zinc-800 bg-[#0c0c0f] py-2 pl-4 pr-2">
            <div className="flex items-center gap-2.5 min-w-0">
              <span className="shrink-0 rounded-md bg-zinc-800 px-2 py-0.5 text-[11px] font-medium text-zinc-300">
                {t.wineCopyLabel}
              </span>
              <code className="truncate font-mono text-xs text-cyan-300">
                {wineOverrideCommand}
              </code>
            </div>
            <button
              type="button"
              title={t.copyWineOverridesTip(wineOverrideCommand)}
              onClick={onCopyLaunch}
              className="shrink-0 rounded-lg bg-zinc-800 px-4 py-1.5 text-xs font-semibold text-zinc-100 hover:bg-cyan-500/20 hover:text-cyan-200 transition"
            >
              {copied ? t.copied : t.copy}
            </button>
          </div>
        </section>

        {/* Editor rápido de OptiScaler.ini */}
        {effectiveIni && (
          <section className="rounded-2xl border border-zinc-800/90 bg-[#141418]">
            <button
              type="button"
              onClick={() => setIniOpen((o) => !o)}
              className="flex w-full items-center justify-between px-6 py-4 text-sm font-semibold text-zinc-100 hover:text-white"
            >
              <span>⚙ {t.iniTitle}</span>
              <span className="text-zinc-500">{iniOpen ? "▾" : "▸"}</span>
            </button>
            {iniOpen && (
              <div className="border-t border-zinc-800/70 px-6 py-5 space-y-5">
                {/* Selector de presets rápidos para OptiScaler.ini */}
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400 mr-1">
                    {t.iniPresetsLabel}
                  </span>
                  <button
                    type="button"
                    onClick={() =>
                      setIniDraft({
                        ...effectiveIni,
                        overlay_menu: true,
                        show_fps: false,
                        dxgi_spoof: true,
                        override_sharpness: true,
                        sharpness: 0.3,
                        hdr_enabled: false,
                        fps_cap: 0,
                      })
                    }
                    className="rounded-lg border border-zinc-700/90 bg-[#0c0c0f] px-3 py-1.5 text-xs font-semibold text-zinc-200 hover:border-cyan-500/50 hover:text-cyan-300 transition"
                  >
                    {t.iniPresetQuality}
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      setIniDraft({
                        ...effectiveIni,
                        overlay_menu: true,
                        show_fps: true,
                        dxgi_spoof: true,
                        override_sharpness: true,
                        sharpness: 0.2,
                        hdr_enabled: false,
                        fps_cap: 0,
                      })
                    }
                    className="rounded-lg border border-zinc-700/90 bg-[#0c0c0f] px-3 py-1.5 text-xs font-semibold text-zinc-200 hover:border-cyan-500/50 hover:text-cyan-300 transition"
                  >
                    {t.iniPresetPerfFg}
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      setIniDraft({
                        ...effectiveIni,
                        overlay_menu: true,
                        show_fps: true,
                        dxgi_spoof: true,
                        override_sharpness: false,
                        sharpness: 0.0,
                        hdr_enabled: false,
                        fps_cap: 0,
                      })
                    }
                    className="rounded-lg border border-zinc-700/90 bg-[#0c0c0f] px-3 py-1.5 text-xs font-semibold text-zinc-200 hover:border-cyan-500/50 hover:text-cyan-300 transition"
                  >
                    {t.iniPresetDebug}
                  </button>
                </div>

                <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
                  <label className="flex items-center gap-2.5 text-sm text-zinc-200 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={effectiveIni.overlay_menu}
                      onChange={(e) =>
                        setIniDraft({
                          ...effectiveIni,
                          overlay_menu: e.target.checked,
                        })
                      }
                      className="h-4 w-4 accent-cyan-400 rounded"
                    />
                    {t.iniOverlay}
                  </label>

                  <label className="flex items-center gap-2.5 text-sm text-zinc-200 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={effectiveIni.show_fps}
                      onChange={(e) =>
                        setIniDraft({
                          ...effectiveIni,
                          show_fps: e.target.checked,
                        })
                      }
                      className="h-4 w-4 accent-cyan-400 rounded"
                    />
                    {t.iniShowFps}
                  </label>

                  <label className="flex items-center gap-2.5 text-sm text-zinc-200 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={effectiveIni.dxgi_spoof}
                      onChange={(e) =>
                        setIniDraft({
                          ...effectiveIni,
                          dxgi_spoof: e.target.checked,
                        })
                      }
                      className="h-4 w-4 accent-cyan-400 rounded"
                    />
                    {t.iniDxgiSpoof}
                  </label>

                  <label className="flex items-center gap-2.5 text-sm text-zinc-200 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={effectiveIni.hdr_enabled}
                      onChange={(e) =>
                        setIniDraft({
                          ...effectiveIni,
                          hdr_enabled: e.target.checked,
                        })
                      }
                      className="h-4 w-4 accent-cyan-400 rounded"
                    />
                    {t.iniHdr}
                  </label>
                </div>

                <div className="grid grid-cols-1 gap-5 sm:grid-cols-3">
                  <div className="flex flex-col gap-2 text-xs text-zinc-400">
                    <div className="flex items-center justify-between gap-2">
                      <label className="flex items-center gap-2 text-xs text-zinc-300 cursor-pointer">
                        <input
                          type="checkbox"
                          checked={effectiveIni.override_sharpness}
                          onChange={(e) =>
                            setIniDraft({
                              ...effectiveIni,
                              override_sharpness: e.target.checked,
                            })
                          }
                          className="h-3.5 w-3.5 accent-cyan-400 rounded"
                        />
                        {t.iniSharpnessToggle}
                      </label>
                      <span className="font-mono text-xs text-cyan-300">
                        {effectiveIni.sharpness.toFixed(2)}
                      </span>
                    </div>
                    <input
                      type="range"
                      min={0}
                      max={1}
                      step={0.05}
                      disabled={!effectiveIni.override_sharpness}
                      value={effectiveIni.sharpness}
                      onChange={(e) =>
                        setIniDraft({
                          ...effectiveIni,
                          sharpness: Number(e.target.value),
                        })
                      }
                      className="h-10 w-full accent-cyan-400 disabled:opacity-40"
                    />
                  </div>

                  <label className="flex flex-col gap-1.5 text-xs text-zinc-400">
                    {t.iniMenuKey}
                    <select
                      value={effectiveIni.shortcut_key}
                      onChange={(e) =>
                        setIniDraft({
                          ...effectiveIni,
                          shortcut_key: e.target.value,
                        })
                      }
                      className="h-10 rounded-xl border border-zinc-700 bg-[#0c0c0f] px-3 text-sm text-zinc-100"
                    >
                      {MENU_KEYS.map((k) => (
                        <option key={k.value} value={k.value}>
                          {k.label}
                        </option>
                      ))}
                    </select>
                  </label>

                  <label className="flex flex-col gap-1.5 text-xs text-zinc-400">
                    {t.iniFpsCap}
                    <input
                      type="number"
                      min={0}
                      max={1000}
                      value={effectiveIni.fps_cap}
                      onChange={(e) =>
                        setIniDraft({
                          ...effectiveIni,
                          fps_cap: Math.max(0, Number(e.target.value) || 0),
                        })
                      }
                      className="h-10 rounded-xl border border-zinc-700 bg-[#0c0c0f] px-3 text-sm font-mono text-zinc-100"
                    />
                  </label>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-3 border-t border-zinc-800/70 pt-4">
                  {/* Presets guardados por el usuario */}
                  <div className="flex-1 min-w-[260px] space-y-2.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-xs font-semibold uppercase tracking-wider text-purple-300/90">
                        {t.iniSavedPresetsLabel}
                      </span>
                      {iniPresets.length === 0 ? (
                        <span className="text-xs text-zinc-500">
                          {t.iniSavedPresetsEmpty}
                        </span>
                      ) : (
                        iniPresets.map((preset) =>
                          renamingId === preset.id ? (
                            <div
                              key={preset.id}
                              className="inline-flex items-center gap-1 rounded-lg border border-purple-500/50 bg-[#0c0c0f] px-2 py-1"
                            >
                              <input
                                type="text"
                                value={renameDraft}
                                onChange={(e) => setRenameDraft(e.target.value)}
                                onKeyDown={(e) => {
                                  if (e.key === "Enter" && renameDraft.trim()) {
                                    void onRenameIniPreset(
                                      preset.id,
                                      renameDraft.trim()
                                    )
                                      .then(() => {
                                        setRenamingId(null);
                                        setPresetError(null);
                                      })
                                      .catch((err) => setPresetError(String(err)));
                                  } else if (e.key === "Escape") {
                                    setRenamingId(null);
                                  }
                                }}
                                autoFocus
                                className="w-28 bg-transparent text-xs text-zinc-100 outline-none"
                              />
                              <button
                                type="button"
                                onClick={() => {
                                  if (!renameDraft.trim()) return;
                                  void onRenameIniPreset(
                                    preset.id,
                                    renameDraft.trim()
                                  )
                                    .then(() => {
                                      setRenamingId(null);
                                      setPresetError(null);
                                    })
                                    .catch((err) => setPresetError(String(err)));
                                }}
                                className="rounded px-1.5 py-0.5 text-[11px] font-semibold text-purple-300 hover:bg-purple-500/20"
                              >
                                {t.iniRenameConfirm}
                              </button>
                              <button
                                type="button"
                                onClick={() => setRenamingId(null)}
                                className="rounded px-1 py-0.5 text-[11px] text-zinc-400 hover:text-zinc-200"
                              >
                                ×
                              </button>
                            </div>
                          ) : (
                            <div
                              key={preset.id}
                              className="inline-flex items-center rounded-lg border border-purple-500/35 bg-purple-500/10 overflow-hidden"
                            >
                              <button
                                type="button"
                                title={t.iniApplyPresetTip}
                                onClick={() => {
                                  setIniDraft(preset.config);
                                  onSaveIni(preset.config);
                                }}
                                className="px-2.5 py-1 text-xs font-semibold text-purple-200 hover:bg-purple-500/20 transition"
                              >
                                {preset.name}
                              </button>
                              <button
                                type="button"
                                title={t.iniRenamePresetTip}
                                onClick={() => {
                                  setRenamingId(preset.id);
                                  setRenameDraft(preset.name);
                                }}
                                className="px-1.5 py-1 text-[11px] text-purple-300/70 hover:bg-purple-500/20 hover:text-purple-100 transition"
                              >
                                ✎
                              </button>
                              <button
                                type="button"
                                title={t.iniDeletePresetTip}
                                onClick={() => void onDeleteIniPreset(preset.id)}
                                className="px-1.5 py-1 text-xs text-zinc-400 hover:bg-red-500/20 hover:text-red-300 transition"
                              >
                                ×
                              </button>
                            </div>
                          )
                        )
                      )}
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                      <input
                        type="text"
                        value={newPresetName}
                        onChange={(e) => {
                          setNewPresetName(e.target.value);
                          setPresetError(null);
                        }}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" && newPresetName.trim()) {
                            void onSaveIniPreset(
                              newPresetName.trim(),
                              effectiveIni
                            )
                              .then(() => {
                                setNewPresetName("");
                                setPresetError(null);
                              })
                              .catch((err) => setPresetError(String(err)));
                          }
                        }}
                        placeholder={t.iniSavePresetPlaceholder}
                        className="h-9 w-64 max-w-full rounded-xl border border-zinc-700/90 bg-[#0c0c0f] px-3 text-xs text-zinc-100 placeholder:text-zinc-500 outline-none focus:border-purple-500/60"
                      />
                      <button
                        type="button"
                        disabled={!newPresetName.trim()}
                        onClick={() => {
                          void onSaveIniPreset(
                            newPresetName.trim(),
                            effectiveIni
                          )
                            .then(() => {
                              setNewPresetName("");
                              setPresetError(null);
                            })
                            .catch((err) => setPresetError(String(err)));
                        }}
                        className="h-9 rounded-xl border border-purple-500/45 bg-purple-500/15 px-3.5 text-xs font-semibold text-purple-200 hover:bg-purple-500/25 transition disabled:opacity-40"
                      >
                        {t.iniSavePresetBtn}
                      </button>
                      {presetError && (
                        <span className="text-xs text-red-400">{presetError}</span>
                      )}
                    </div>
                  </div>

                  <button
                    type="button"
                    onClick={() => {
                      onSaveIni(effectiveIni);
                      setIniDraft(null);
                    }}
                    className="shrink-0 rounded-xl bg-cyan-500/15 border border-cyan-500/45 px-5 py-2.5 text-sm font-semibold text-cyan-300 hover:bg-cyan-500/25 transition"
                  >
                    {iniSaved ? `✓ ${t.iniSaved}` : t.iniSave}
                  </button>
                </div>
              </div>
            )}
          </section>
        )}

        {/* Selector de versiones de DLLs de upscalers por juego (Pruebas A/B) */}
        <section className="rounded-2xl border border-zinc-800/90 bg-[#141418]">
          <button
            type="button"
            onClick={() => setDllPanelOpen((o) => !o)}
            className="flex w-full items-center justify-between px-6 py-4 text-sm font-semibold text-zinc-100 hover:text-white"
          >
            <div className="flex items-center gap-2.5">
              <span>⇄ {t.dllSelectorTitle}</span>
              {activeDllOverrideCount > 0 && (
                <span className="rounded-full border border-purple-500/45 bg-purple-500/15 px-2.5 py-0.5 text-[11px] font-semibold text-purple-200">
                  {activeDllOverrideCount} {t.dllAppliedBadge}
                </span>
              )}
            </div>
            <span className="text-zinc-500">{dllPanelOpen ? "▾" : "▸"}</span>
          </button>

          {dllPanelOpen && (
            <div className="border-t border-zinc-800/70 px-6 py-5 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-zinc-400">{t.dllSelectorSubtitle}</p>
                {dllNotice && (
                  <span className="rounded-lg border border-emerald-500/35 bg-emerald-500/10 px-2.5 py-1 text-xs font-medium text-emerald-300">
                    {dllNotice}
                  </span>
                )}
              </div>

              <div className="space-y-3">
                {UPSCALER_DLL_SLOTS.map((slot) => {
                  const versions = dllVersions.filter((v) => v.kind === slot.kind);
                  const selectedId = gameDllOverrides[slot.kind] ?? "";
                  const selectedEntry = versions.find((v) => v.id === selectedId);
                  const isAdding = addingDllKind === slot.kind;

                  return (
                    <div
                      key={slot.kind}
                      className="rounded-xl border border-zinc-800/80 bg-[#0c0c0f] p-3.5 space-y-2.5"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="text-xs font-bold uppercase tracking-wider text-purple-300">
                              {slot.title}
                            </span>
                            <code className="font-mono text-xs text-zinc-400">
                              {slot.dllName}
                            </code>
                          </div>
                        </div>

                        <div className="flex flex-wrap items-center gap-2">
                          <select
                            value={selectedId}
                            disabled={busy !== null}
                            onChange={(e) =>
                              void onSelectGameDllOverride(
                                slot.kind,
                                e.target.value || null
                              )
                            }
                            className="h-9 min-w-[220px] rounded-lg border border-zinc-700/90 bg-[#141418] px-3 text-xs text-zinc-100 outline-none focus:border-purple-500/60"
                          >
                            <option value="">{t.dllDefaultGlobal}</option>
                            {versions.map((v) => (
                              <option key={v.id} value={v.id}>
                                {v.label} ({formatMb(v.size_bytes)})
                              </option>
                            ))}
                          </select>

                          {selectedEntry && (
                            <button
                              type="button"
                              title={t.dllDeleteTip}
                              disabled={busy !== null}
                              onClick={() => void onDeleteDllVersion(selectedEntry.id)}
                              className="flex h-9 w-9 items-center justify-center rounded-lg border border-zinc-800 bg-[#141418] text-zinc-400 hover:border-red-500/50 hover:text-red-300 transition"
                            >
                              <TrashIcon className="w-3.5 h-3.5" />
                            </button>
                          )}

                          <button
                            type="button"
                            disabled={busy !== null}
                            onClick={() => {
                              setAddingDllKind(isAdding ? null : slot.kind);
                              setNewDllLabel("");
                            }}
                            className="h-9 rounded-lg border border-purple-500/45 bg-purple-500/15 px-3 text-xs font-semibold text-purple-200 hover:bg-purple-500/25 transition"
                          >
                            {t.dllAddVersionBtn}
                          </button>
                        </div>
                      </div>

                      {isAdding && (
                        <div className="flex flex-wrap items-center gap-2 border-t border-zinc-800/70 pt-2.5">
                          <input
                            type="text"
                            value={newDllLabel}
                            onChange={(e) => setNewDllLabel(e.target.value)}
                            placeholder={t.dllLabelPrompt}
                            autoFocus
                            className="h-8 flex-1 min-w-[180px] rounded-lg border border-zinc-700 bg-[#141418] px-3 text-xs text-zinc-100 placeholder:text-zinc-500 outline-none focus:border-purple-500/60"
                          />
                          <button
                            type="button"
                            onClick={() => {
                              void onImportDllVersion(
                                slot.kind,
                                newDllLabel.trim()
                              ).then(() => {
                                setAddingDllKind(null);
                                setNewDllLabel("");
                              });
                            }}
                            className="h-8 rounded-lg bg-purple-500/25 border border-purple-400/50 px-3 text-xs font-semibold text-purple-100 hover:bg-purple-500/35 transition"
                          >
                            {t.dllAddVersionBtn}
                          </button>
                          <button
                            type="button"
                            onClick={() => setAddingDllKind(null)}
                            className="h-8 rounded-lg px-2.5 text-xs text-zinc-400 hover:text-zinc-200"
                          >
                            {t.iniRenameCancel}
                          </button>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </section>

        {/* Advertencia no bloqueante de posibles conflictos de hooks */}
        {!installed && modConflictWarning && (
          <div className="flex items-start gap-3 rounded-2xl border border-amber-500/45 bg-gradient-to-r from-amber-500/15 via-purple-500/10 to-transparent px-5 py-4 text-amber-100">
            <span className="mt-0.5 text-lg leading-none text-amber-300 shrink-0">
              ⚠
            </span>
            <div className="min-w-0 space-y-1">
              <div className="text-sm font-semibold text-amber-200">
                {t.conflictWarningTitle}
              </div>
              <p className="text-xs leading-relaxed text-amber-100/85">
                {t.conflictWarningBody(
                  modConflictWarning.customCoreLabel,
                  modConflictWarning.conflictingMods.join(", ")
                )}
              </p>
            </div>
          </div>
        )}

        {/* Grid de mods listos en caché */}
        <section className="space-y-3.5">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold uppercase tracking-wider text-zinc-400">
              {t.modsReady(cachedComponents.length)}
            </h3>
            {missingSelectedCount > 0 && !installed && (
              <button
                onClick={onGoToDownloads}
                className="text-xs font-medium text-amber-300 hover:text-amber-200 transition"
              >
                {t.missingFromPreset(missingSelectedCount)}
              </button>
            )}
          </div>

          {cachedComponents.length === 0 ? (
            <div className="rounded-2xl border border-zinc-800/80 bg-[#141418] p-8 text-center space-y-4">
              <p className="text-sm text-zinc-400">{t.noCachedMods}</p>
              <button
                onClick={onGoToDownloads}
                className="rounded-xl bg-gradient-to-r from-sky-500 to-cyan-400 px-5 py-2.5 text-sm font-semibold text-zinc-950 hover:brightness-110 transition"
              >
                {t.goToDownloads}
              </button>
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              {cachedComponents.map((comp) => {
                const checked = selectedInstallIds.includes(comp.id);
                const cState = cacheMap.get(comp.id);
                const locked = !!installed || comp.id === "optiscaler";

                return (
                  <label
                    key={comp.id}
                    className={`flex items-center justify-between gap-3 rounded-xl border p-4 transition ${
                      checked
                        ? "border-cyan-500/40 bg-[#141418]"
                        : "border-zinc-800/70 bg-[#141418]/50 opacity-70"
                    } ${locked ? "" : "cursor-pointer hover:border-zinc-700"}`}
                  >
                    <div className="flex items-center gap-3.5 min-w-0">
                      <input
                        type="checkbox"
                        checked={checked}
                        disabled={locked || busy !== null}
                        onChange={() => onToggleInstallId(comp.id)}
                        className="h-4 w-4 shrink-0 accent-cyan-400 rounded"
                      />
                      <div className="min-w-0">
                        <div className="truncate text-[15px] font-medium text-zinc-100">
                          {comp.name}
                        </div>
                        <div className="mt-0.5 flex items-center gap-2 text-xs text-zinc-500">
                          <span>{CAT_BADGE[comp.category]}</span>
                          <span>·</span>
                          <span className="font-mono text-zinc-400">
                            {cState?.cached_tag ?? "local"}
                          </span>
                        </div>
                      </div>
                    </div>
                    <span className="shrink-0 font-mono text-xs text-zinc-300">
                      {formatMb(cState?.size_bytes)}
                    </span>
                  </label>
                );
              })}
            </div>
          )}
        </section>
      </div>

      {/* Barra de acción inferior sticky */}
      <div className="shrink-0 border-t border-zinc-800/80 bg-[#111115]/95 px-8 py-4 backdrop-blur flex items-center justify-between gap-4">
        <div className="text-sm text-zinc-400">
          {installed ? (
            <span>
              {t.managedFiles(installed.files_count)}{" "}
              <code className="font-mono text-cyan-300">{installed.proxy_dll}</code>
            </span>
          ) : (
            <span>
              <strong className="text-zinc-100">{readySelectedIds.length}</strong>{" "}
              {t.modsToCopy(readySelectedIds.length)} ·{" "}
              <span className="font-mono font-semibold text-cyan-300">
                ~{formatMb(copyBytes)}
              </span>{" "}
              {t.toCopy}
            </span>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-2.5">
          <button
            type="button"
            title={t.copyWineOverridesTip(wineOverrideCommand)}
            onClick={onCopyLaunch}
            className="rounded-xl border border-zinc-700/90 bg-[#141418] px-3.5 py-3 text-xs font-semibold text-zinc-300 hover:border-cyan-500/45 hover:text-cyan-300 transition"
          >
            {copied ? `✓ ${t.copied}` : t.copyWineOverridesBtn}
          </button>

          <button
            onClick={installed ? onUninstall : onInstall}
            disabled={
              busy !== null ||
              (!installed &&
                (game.report.has_existing_opti_install || readySelectedIds.length === 0))
            }
            className={`rounded-xl px-6 py-3 text-sm font-semibold transition disabled:opacity-50 ${
              installed
                ? "border border-zinc-700 bg-[#18181b] text-zinc-100 hover:border-red-500/50 hover:text-red-300"
                : "bg-gradient-to-r from-sky-500 to-cyan-400 text-zinc-950 hover:brightness-110 shadow-md shadow-cyan-500/20"
            }`}
          >
            {busy === "install"
              ? t.installing
              : busy === "uninstall"
                ? t.uninstalling
                : installed
                  ? t.uninstallBtn
                  : t.installBtn}
          </button>
        </div>
      </div>
    </div>
  );
}
