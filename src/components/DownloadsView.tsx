import { useState } from "react";
import { getModDescription, STRINGS, type Lang } from "../i18n";
import { AddCustomModModal } from "./AddCustomModModal";
import { DarkSelect } from "./DarkSelect";
import { TrashIcon } from "./Icons";
import {
  ReleaseNotesModal,
  type ReleaseNotesTarget,
} from "./ReleaseNotesModal";
import type {
  CacheDownloadProgress,
  CacheStatus,
  CatalogViewPayload,
  ComponentCategory,
  CustomModInput,
} from "../types/catalog";

interface DownloadsViewProps {
  lang: Lang;
  catalogView: CatalogViewPayload | null;
  cacheStatus: CacheStatus | null;
  cacheMap: Map<string, CatalogViewPayload["cache"]["components"][number]>;
  selectedDownloadIds: string[];
  activeProgress: CacheDownloadProgress | null;
  busy: string | null;
  includeSetupBat: boolean;
  lastExportDir: string | null;
  rateLimitMinutes: number | null;
  hasGithubToken: boolean;
  hasCustomOptiDll: boolean;
  optiScalerChannel: string | null;
  onToggleDownloadId: (id: string) => void;
  onSelectAll: () => void;
  onClearSelection: () => void;
  onSelectRecommended: () => void;
  onDownloadSelected: () => void;
  onDownloadSingle: (id: string) => void;
  onDeleteCached: (id: string) => void;
  onCleanupCache: () => void;
  cleanupNotice: string | null;
  onImportLocal: () => void;
  onChangeCacheDir: () => void;
  onSaveGithubToken: (token: string | null) => Promise<void>;
  onPickCustomOptiDll: () => void;
  onClearCustomOptiDll: () => void;
  onChangeOptiScalerChannel: (channelId: string) => void;
  onToggleSetupBat: (v: boolean) => void;
  onExportPortable: () => void;
  onOpenExportedDir: (path: string) => void;
  onOpenExternalUrl: (url: string) => void;
  onAddCustomMod: (input: CustomModInput) => Promise<void>;
  onRemoveCustomMod: (id: string) => void;
  customModsNotice: string | null;
  onExportCustomMods: () => void;
  onImportCustomMods: () => void;
}

const CATEGORY_LABEL: Record<ComponentCategory, string> = {
  upscaler_core: "Core",
  frame_generation: "Frame Gen",
  xess_library: "Upscaler",
  dlss_and_mods: "Plugin / Mod",
};

function formatMb(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "—";
  const mb = bytes / (1024 * 1024);
  if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
  return mb < 0.1 ? `${Math.round(bytes / 1024)} KB` : `${mb.toFixed(1)} MB`;
}

function formatTotalBytes(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "0 MB";
  return formatMb(bytes);
}

export function DownloadsView({
  lang,
  catalogView,
  cacheStatus,
  cacheMap,
  selectedDownloadIds,
  activeProgress,
  busy,
  includeSetupBat,
  lastExportDir,
  rateLimitMinutes,
  hasGithubToken,
  hasCustomOptiDll,
  optiScalerChannel,
  onToggleDownloadId,
  onSelectAll,
  onClearSelection,
  onSelectRecommended,
  onDownloadSelected,
  onDownloadSingle,
  onDeleteCached,
  onCleanupCache,
  cleanupNotice,
  onImportLocal,
  onChangeCacheDir,
  onSaveGithubToken,
  onPickCustomOptiDll,
  onClearCustomOptiDll,
  onChangeOptiScalerChannel,
  onToggleSetupBat,
  onExportPortable,
  onOpenExportedDir,
  onOpenExternalUrl,
  onAddCustomMod,
  onRemoveCustomMod,
  customModsNotice,
  onExportCustomMods,
  onImportCustomMods,
}: DownloadsViewProps) {
  const t = STRINGS[lang];
  const [tokenOpen, setTokenOpen] = useState(false);
  const [tokenDraft, setTokenDraft] = useState("");
  const [tokenError, setTokenError] = useState<string | null>(null);
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [releaseNotesTarget, setReleaseNotesTarget] =
    useState<ReleaseNotesTarget | null>(null);
  const components = catalogView?.catalog.components ?? [];
  const remoteVersions = cacheStatus?.remote_versions ?? {};
  const optiComp = components.find((c) => c.id === "optiscaler");
  const optiChannels = optiComp?.github?.channels?.length
    ? optiComp.github.channels
    : [
        {
          id: "official-nightly",
          label: "Official Nightly",
          repo: optiComp?.github?.repo ?? "optiscaler/OptiScaler-nightly",
          include_prereleases: true,
        },
      ];
  const activeChannelValue = hasCustomOptiDll
    ? "__custom_local__"
    : optiChannels.some((ch) => ch.id === optiScalerChannel)
      ? (optiScalerChannel as string)
      : optiChannels[0].id;

  const activeCompName = activeProgress
    ? components.find((c) => c.id === activeProgress.component_id)?.name ??
      activeProgress.component_id
    : null;
  const pct =
    activeProgress && activeProgress.total_bytes > 0
      ? Math.min(
          100,
          Math.round((activeProgress.downloaded_bytes / activeProgress.total_bytes) * 100)
        )
      : 0;

  const exportableCount = components.filter(
    (c) =>
      Boolean(cacheMap.get(c.id)?.is_file_present) &&
      (selectedDownloadIds.includes(c.id) || c.source_type === "local_import")
  ).length;

  return (
    <div className="flex h-full flex-col">
      {/* Barra superior */}
      <div className="shrink-0 border-b border-zinc-800/80 bg-[#111115] px-8 py-5 flex flex-wrap items-center justify-between gap-4">
        <div>
          <h2 className="text-2xl font-bold tracking-tight text-white">
            {t.dlTitle}
          </h2>
          <p className="text-sm text-zinc-400 mt-0.5">{t.dlSubtitle}</p>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <button
            type="button"
            disabled={busy !== null}
            title={t.addCustomModTip}
            onClick={() => setAddModalOpen(true)}
            className="rounded-xl border border-cyan-500/40 bg-cyan-500/10 px-4 py-2.5 text-sm font-semibold text-cyan-300 hover:border-cyan-400/70 hover:bg-cyan-500/20 transition disabled:opacity-50"
          >
            {t.addCustomModBtn}
          </button>
          <button
            type="button"
            disabled={busy !== null}
            title={t.exportCustomModsTip}
            onClick={onExportCustomMods}
            className="rounded-xl border border-zinc-800 bg-[#141418] px-3 py-2.5 text-xs font-semibold text-zinc-300 hover:border-cyan-500/45 hover:text-cyan-300 transition disabled:opacity-50"
          >
            {t.exportCustomModsBtn}
          </button>
          <button
            type="button"
            disabled={busy !== null}
            title={t.importCustomModsTip}
            onClick={onImportCustomMods}
            className="rounded-xl border border-zinc-800 bg-[#141418] px-3 py-2.5 text-xs font-semibold text-zinc-300 hover:border-cyan-500/45 hover:text-cyan-300 transition disabled:opacity-50"
          >
            {t.importCustomModsBtn}
          </button>
          {customModsNotice && (
            <span className="rounded-lg border border-emerald-500/35 bg-emerald-500/10 px-2.5 py-1.5 text-xs font-semibold text-emerald-300">
              {customModsNotice}
            </span>
          )}
          <button
            type="button"
            disabled={busy !== null}
            onClick={onSelectAll}
            className="rounded-xl border border-zinc-800 bg-[#141418] px-4 py-2.5 text-sm font-semibold text-zinc-200 hover:border-zinc-600 transition disabled:opacity-50"
          >
            {t.selectAll}
          </button>
          <button
            type="button"
            disabled={busy !== null || selectedDownloadIds.length === 0}
            onClick={onClearSelection}
            className="rounded-xl border border-zinc-800 bg-[#141418] px-4 py-2.5 text-sm font-semibold text-zinc-300 hover:border-zinc-600 hover:text-zinc-100 transition disabled:opacity-40 disabled:cursor-not-allowed"
          >
            {t.uncheckAll}
          </button>
          <button
            type="button"
            disabled={busy !== null}
            onClick={onSelectRecommended}
            className="rounded-xl border border-zinc-800 bg-[#141418] px-4 py-2.5 text-sm font-semibold text-cyan-300 hover:border-cyan-500/45 transition disabled:opacity-50"
          >
            {t.onlyRecommended}
          </button>
          <button
            type="button"
            disabled={busy !== null || selectedDownloadIds.length === 0}
            title={
              selectedDownloadIds.length === 0
                ? t.downloadSelectedEmptyTip
                : undefined
            }
            onClick={onDownloadSelected}
            className={`rounded-xl px-5 py-2.5 text-sm font-semibold transition ${
              selectedDownloadIds.length === 0 && busy !== "cache"
                ? "border border-zinc-800 bg-zinc-900/80 text-zinc-500 cursor-not-allowed"
                : "bg-gradient-to-r from-sky-500 to-cyan-400 text-zinc-950 shadow-sm shadow-cyan-500/20 hover:brightness-110 disabled:opacity-50"
            }`}
          >
            {busy === "cache"
              ? t.downloading
              : t.downloadSelected(selectedDownloadIds.length)}
          </button>
        </div>
      </div>

      {/* Carpeta de caché configurable + OptiScaler.dll Custom + GitHub Token (PAT) */}
      <div className="shrink-0 border-b border-zinc-800/60 bg-[#0e0e12] px-8 py-3.5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="min-w-0 flex flex-wrap items-center gap-2.5 text-sm">
            <span className="shrink-0 text-zinc-400 font-medium">{t.cacheFolder}</span>
            <code
              title={catalogView?.cache.cache_root ?? ""}
              className="truncate max-w-md font-mono text-xs text-zinc-200 bg-[#141418] border border-zinc-800/80 rounded-lg px-2.5 py-1"
            >
              {catalogView?.cache.cache_root ?? "…"}
            </code>
            <span className="shrink-0 rounded-lg border border-zinc-800 bg-[#141418] px-2.5 py-1 font-mono text-xs font-semibold text-cyan-300">
              {formatTotalBytes(catalogView?.cache.total_bytes)}
            </span>
            <button
              type="button"
              title={t.cleanCacheTip}
              disabled={busy !== null}
              onClick={onCleanupCache}
              className="shrink-0 rounded-lg border border-zinc-800 bg-[#141418] px-3 py-1 text-xs font-semibold text-zinc-300 hover:border-amber-500/45 hover:text-amber-300 transition disabled:opacity-50"
            >
              {t.cleanCacheBtn}
            </button>
            {cleanupNotice && (
              <span className="shrink-0 rounded-lg border border-emerald-500/35 bg-emerald-500/10 px-2.5 py-1 text-xs font-semibold text-emerald-300">
                {cleanupNotice}
              </span>
            )}
          </div>
          <div className="flex shrink-0 flex-wrap items-center gap-2.5">
            <div
              title={t.optiChannelTip}
              className="flex items-center gap-2 rounded-xl border border-zinc-800 bg-[#141418] px-3 py-2"
            >
              <span className="text-xs font-medium text-zinc-400 shrink-0">
                {t.optiChannelLabel}
              </span>
              <div className="min-w-[210px]">
                <DarkSelect
                  ariaLabel={t.optiChannelLabel}
                  disabled={busy !== null}
                  value={activeChannelValue}
                  onChange={onChangeOptiScalerChannel}
                  options={[
                    ...optiChannels.map((ch) => ({
                      value: ch.id,
                      label: `${ch.label} (${ch.repo})`,
                    })),
                    {
                      value: "__custom_local__",
                      label: t.optiChannelCustomOption,
                    },
                  ]}
                  className="bg-transparent text-xs font-semibold text-zinc-100"
                />
              </div>
            </div>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                title={t.customOptiTip}
                disabled={busy !== null}
                onClick={onPickCustomOptiDll}
                className={`rounded-xl border px-4 py-2 text-sm font-semibold transition disabled:opacity-50 ${
                  hasCustomOptiDll
                    ? "border-cyan-500/50 bg-cyan-500/15 text-cyan-300"
                    : "border-zinc-800 bg-[#141418] text-zinc-200 hover:border-cyan-500/45 hover:text-cyan-300"
                }`}
              >
                ⚙ {hasCustomOptiDll ? t.customOptiActive : t.customOptiBtn}
              </button>
              {hasCustomOptiDll && (
                <button
                  type="button"
                  disabled={busy !== null}
                  title={t.customOptiResetTip}
                  onClick={onClearCustomOptiDll}
                  className="rounded-xl border border-red-500/35 bg-red-500/10 px-3 py-2 text-xs font-semibold text-red-300 hover:bg-red-500/20 hover:border-red-400/60 transition"
                >
                  {t.customOptiRevertBtn}
                </button>
              )}
            </div>
            <button
              type="button"
              title={t.githubTokenTip}
              disabled={busy !== null}
              onClick={() => setTokenOpen((o) => !o)}
              className={`rounded-xl border px-4 py-2 text-sm font-semibold transition disabled:opacity-50 ${
                hasGithubToken
                  ? "border-emerald-500/45 bg-emerald-500/10 text-emerald-300"
                  : "border-zinc-800 bg-[#141418] text-zinc-200 hover:border-amber-500/45 hover:text-amber-300"
              }`}
            >
              🔑 {hasGithubToken ? t.githubTokenActive : t.githubTokenBtn}
            </button>
            <button
              type="button"
              title={t.changeFolderTip}
              disabled={busy !== null}
              onClick={onChangeCacheDir}
              className="rounded-xl border border-zinc-800 bg-[#141418] px-4 py-2 text-sm font-semibold text-zinc-200 hover:border-cyan-500/45 hover:text-cyan-300 transition disabled:opacity-50"
            >
              {t.changeFolder}
            </button>
          </div>
        </div>

        {tokenOpen && (
          <div className="flex flex-wrap items-center gap-2 pt-1">
            <input
              type="password"
              value={tokenDraft}
              onChange={(e) => {
                setTokenDraft(e.target.value);
                if (tokenError) setTokenError(null);
              }}
              placeholder={t.githubTokenPlaceholder}
              className="h-9 flex-1 min-w-[240px] rounded-xl border border-zinc-700 bg-[#141418] px-3 text-xs font-mono text-zinc-100 placeholder:text-zinc-500 outline-none focus:border-cyan-500/60"
            />
            <button
              type="button"
              disabled={!tokenDraft.trim() || busy !== null}
              onClick={() => {
                setTokenError(null);
                void onSaveGithubToken(tokenDraft.trim())
                  .then(() => {
                    setTokenDraft("");
                    setTokenOpen(false);
                  })
                  .catch((err) => {
                    setTokenError(err instanceof Error ? err.message : String(err));
                  });
              }}
              className="rounded-xl bg-cyan-500/20 border border-cyan-500/40 px-3.5 py-1.5 text-xs font-semibold text-cyan-300 hover:bg-cyan-500/30 transition disabled:opacity-40"
            >
              {t.githubTokenSave}
            </button>
            {hasGithubToken && (
              <button
                type="button"
                disabled={busy !== null}
                onClick={() => {
                  setTokenError(null);
                  void onSaveGithubToken(null)
                    .then(() => {
                      setTokenOpen(false);
                    })
                    .catch((err) => {
                      setTokenError(err instanceof Error ? err.message : String(err));
                    });
                }}
                className="rounded-xl border border-red-500/35 bg-red-500/10 px-3 py-1.5 text-xs font-semibold text-red-300 hover:bg-red-500/20 transition"
              >
                {t.githubTokenClear}
              </button>
            )}
            {tokenError && (
              <p className="w-full text-xs text-red-400">{tokenError}</p>
            )}
          </div>
        )}
      </div>

      {/* Banner amarillo/naranja de Rate Limit de GitHub (HTTP 403) */}
      {rateLimitMinutes !== null && (
        <div className="shrink-0 border-b border-amber-500/35 bg-gradient-to-r from-amber-500/20 via-orange-500/15 to-transparent px-8 py-3 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5 text-xs font-semibold text-amber-200">
            <span className="h-2.5 w-2.5 shrink-0 rounded-full bg-amber-400" />
            <span>{t.rateLimitBanner(rateLimitMinutes)}</span>
          </div>
          <button
            type="button"
            onClick={() => setTokenOpen(true)}
            className="shrink-0 rounded-lg border border-amber-400/45 bg-amber-400/20 px-3 py-1 text-xs font-bold text-amber-100 hover:bg-amber-400/30 transition"
          >
            🔑 {t.githubTokenBtn}
          </button>
        </div>
      )}

      {/* Progreso real */}
      {busy === "cache" && activeProgress && (
        <div className="shrink-0 border-b border-cyan-500/25 bg-cyan-500/5 px-8 py-3.5 space-y-2">
          <div className="flex items-center justify-between text-sm">
            <span className="font-semibold text-cyan-300">
              {activeCompName}…
            </span>
            <span className="font-mono text-xs text-zinc-200">
              {pct}% · {formatMb(activeProgress.downloaded_bytes)} /{" "}
              {formatMb(activeProgress.total_bytes)}
            </span>
          </div>
          <div className="h-2 w-full overflow-hidden rounded-full bg-zinc-800">
            <div
              className="h-full rounded-full bg-gradient-to-r from-sky-500 to-cyan-400 transition-all duration-300"
              style={{ width: `${pct}%` }}
            />
          </div>
        </div>
      )}

      {/* Lista de tarjetas */}
      <div className="flex-1 overflow-y-auto px-8 py-6 space-y-3">
        {components.map((comp) => {
          const isLocal = comp.source_type === "local_import";
          const checked = selectedDownloadIds.includes(comp.id);
          const cState = cacheMap.get(comp.id);
          const cached = Boolean(cState?.is_file_present);
          const remote = remoteVersions[comp.id];
          const effectiveRepo =
            cState?.configured_repo && cState.configured_repo !== "local"
              ? cState.configured_repo
              : comp.github?.repo ?? null;
          const githubUrl =
            !isLocal && effectiveRepo ? `https://github.com/${effectiveRepo}` : null;
          const approxBytes = cached
            ? cState?.size_bytes
            : remote?.size_bytes ?? null;
          const isOutdated =
            cached &&
            ((remote && cState?.cached_tag !== remote.tag_name) ||
              cState?.repo_matches_cache === false);

          return (
            <div
              key={comp.id}
              className={`rounded-2xl border p-5 transition flex flex-col sm:flex-row sm:items-center justify-between gap-4 ${
                checked && !isLocal
                  ? "border-cyan-500/35 bg-[#141418]"
                  : "border-zinc-800/80 bg-[#141418]/70"
              }`}
            >
              <div className="flex items-start gap-3.5 min-w-0">
                <input
                  type="checkbox"
                  checked={checked && !isLocal}
                  disabled={isLocal || busy !== null}
                  onChange={() => onToggleDownloadId(comp.id)}
                  className="mt-1 h-4 w-4 shrink-0 accent-cyan-400 rounded disabled:opacity-30"
                />
                <div className="min-w-0 space-y-1.5">
                  <div className="flex flex-wrap items-center gap-2.5">
                    <span className="text-base font-semibold text-zinc-100">
                      {comp.name}
                    </span>
                    <span className="rounded-md bg-zinc-800/90 px-2.5 py-0.5 text-xs font-medium text-zinc-300">
                      {comp.install_subdir ? "Custom" : CATEGORY_LABEL[comp.category]}
                    </span>
                    {comp.user_custom && (
                      <span className="rounded-md border border-cyan-500/30 bg-cyan-500/10 px-2 py-0.5 text-xs font-medium text-cyan-300">
                        {t.userCustomBadge}
                      </span>
                    )}
                    {isLocal || !githubUrl ? (
                      <span className="rounded-md border border-amber-500/30 bg-amber-500/10 px-2.5 py-0.5 text-xs font-medium text-amber-300">
                        Local
                      </span>
                    ) : (
                      <button
                        type="button"
                        title={githubUrl}
                        onClick={() => onOpenExternalUrl(githubUrl)}
                        className="cursor-pointer rounded-md border border-sky-500/25 bg-sky-500/10 px-2.5 py-0.5 text-xs font-medium text-sky-300 hover:border-sky-400/60 hover:bg-sky-500/20 hover:text-sky-200 transition"
                      >
                        GitHub
                      </button>
                    )}
                  </div>
                  <p className="text-sm text-zinc-400 line-clamp-2">
                    {getModDescription(lang, comp.id, comp.description)}
                  </p>
                  <div className="flex flex-wrap items-center gap-4 font-mono text-xs pt-0.5">
                    <span className={cached ? "text-emerald-400" : "text-zinc-500"}>
                      {t.cacheTag} {cached ? cState?.cached_tag ?? "local" : t.notDownloaded}
                    </span>
                    {remote && (
                      <span className="inline-flex items-center gap-2">
                        <span
                          className={
                            isOutdated ? "text-cyan-300 font-semibold" : "text-zinc-400"
                          }
                        >
                          {t.latestTag} {remote.tag_name}
                        </span>
                        {(remote.release_notes || remote.release_url) && (
                          <button
                            type="button"
                            title={t.whatsNewTip}
                            onClick={() =>
                              setReleaseNotesTarget({
                                modName: comp.name,
                                tagName: remote.tag_name,
                                releaseNotes: remote.release_notes ?? null,
                                releaseUrl: remote.release_url ?? null,
                                isOutdated: Boolean(isOutdated),
                              })
                            }
                            className={`font-sans rounded-md border px-2 py-0.5 text-[11px] font-medium transition cursor-pointer ${
                              isOutdated
                                ? "border-cyan-500/40 bg-cyan-500/10 text-cyan-300 hover:border-cyan-400/70 hover:bg-cyan-500/20"
                                : "border-zinc-700/80 bg-zinc-800/60 text-zinc-300 hover:border-cyan-500/40 hover:text-cyan-300"
                            }`}
                          >
                            {t.whatsNewBtn}
                          </button>
                        )}
                      </span>
                    )}
                    {approxBytes ? (
                      <span className="text-zinc-300">{formatMb(approxBytes)}</span>
                    ) : null}
                  </div>
                </div>
              </div>

              <div className="flex shrink-0 items-center gap-2.5">
                {isLocal ? (
                  <button
                    type="button"
                    disabled={busy !== null}
                    onClick={onImportLocal}
                    className="rounded-xl border border-zinc-700 bg-[#0c0c0f] px-4 py-2 text-sm font-semibold text-amber-300 hover:border-amber-500/50 transition disabled:opacity-50"
                  >
                    {cached ? t.reimport : t.importLocalBtn}
                  </button>
                ) : (
                  <button
                    type="button"
                    title={t.verifyTip}
                    disabled={busy !== null}
                    onClick={() => onDownloadSingle(comp.id)}
                    className="rounded-xl border border-zinc-700 bg-[#0c0c0f] px-4 py-2 text-sm font-semibold text-zinc-100 hover:border-cyan-500/50 hover:text-cyan-300 transition disabled:opacity-50"
                  >
                    {cached ? (isOutdated ? t.update : t.verify) : t.download}
                  </button>
                )}

                {cached && (
                  <button
                    type="button"
                    title={t.deleteCacheTip}
                    disabled={busy !== null}
                    onClick={() => onDeleteCached(comp.id)}
                    className="rounded-xl border border-zinc-800 bg-[#0c0c0f] p-2.5 text-zinc-400 hover:border-red-500/45 hover:text-red-400 transition disabled:opacity-50"
                  >
                    <TrashIcon className="w-4 h-4" />
                  </button>
                )}

                {comp.user_custom && (
                  <button
                    type="button"
                    title={t.removeCustomModTip}
                    disabled={busy !== null}
                    onClick={() => onRemoveCustomMod(comp.id)}
                    className="rounded-xl border border-red-500/25 bg-red-500/5 px-2.5 py-2 text-xs font-semibold text-red-300/80 hover:border-red-400/60 hover:bg-red-500/15 hover:text-red-200 transition disabled:opacity-50"
                  >
                    {cached ? "×" : <TrashIcon className="w-4 h-4" />}
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>

      {/* Barra inferior: Exportar pack portable */}
      <div className="shrink-0 border-t border-zinc-800/80 bg-[#111115]/95 px-8 py-4 flex flex-wrap items-center justify-between gap-4">
        <div className="flex flex-wrap items-center gap-4">
          <label className="flex items-center gap-2.5 text-sm text-zinc-200 cursor-pointer">
            <input
              type="checkbox"
              checked={includeSetupBat}
              disabled={busy !== null}
              onChange={(e) => onToggleSetupBat(e.target.checked)}
              className="h-4 w-4 accent-cyan-400 rounded"
            />
            {t.includeSetupBat}{" "}
            <code className="font-mono text-xs text-cyan-300">
              setup_windows.bat
            </code>
          </label>

          {lastExportDir && (
            <button
              type="button"
              onClick={() => onOpenExportedDir(lastExportDir)}
              className="rounded-full border border-emerald-500/35 bg-emerald-500/15 px-3.5 py-1.5 text-xs font-semibold text-emerald-300 hover:bg-emerald-500/25 transition"
            >
              {t.exportedOpen}
            </button>
          )}
        </div>

        <button
          type="button"
          disabled={busy !== null}
          onClick={onExportPortable}
          className="rounded-xl border border-cyan-500/45 bg-cyan-500/15 px-5 py-2.5 text-sm font-semibold text-cyan-300 hover:bg-cyan-500/25 transition disabled:opacity-50"
        >
          {busy === "export" ? t.exporting : t.exportPortable(exportableCount)}
        </button>
      </div>

      {addModalOpen && (
        <AddCustomModModal
          lang={lang}
          existingComponents={components}
          onClose={() => setAddModalOpen(false)}
          onSubmit={onAddCustomMod}
        />
      )}

      {releaseNotesTarget && (
        <ReleaseNotesModal
          lang={lang}
          target={releaseNotesTarget}
          onClose={() => setReleaseNotesTarget(null)}
          onOpenExternalUrl={onOpenExternalUrl}
        />
      )}
    </div>
  );
}
