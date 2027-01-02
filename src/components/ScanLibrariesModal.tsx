import { useEffect, useMemo, useState } from "react";
import { STRINGS, type Lang } from "../i18n";
import { scanGameLibraries } from "../lib/tauri";
import type { DiscoveredGame } from "../types/catalog";
import { ScanRadarIcon, SearchIcon } from "./Icons";

interface ScanLibrariesModalProps {
  lang: Lang;
  existingPaths: string[];
  onClose: () => void;
  onImport: (games: DiscoveredGame[]) => Promise<void>;
}

function normPath(p: string): string {
  return p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
}

const SOURCE_BADGE_STYLES: Record<string, string> = {
  Steam: "border-sky-500/35 bg-sky-500/15 text-sky-300",
  "Epic Games": "border-zinc-600/60 bg-zinc-800/80 text-zinc-200",
  Heroic: "border-cyan-500/35 bg-cyan-500/15 text-cyan-300",
  Lutris: "border-amber-500/35 bg-amber-500/15 text-amber-300",
};

export function ScanLibrariesModal({
  lang,
  existingPaths,
  onClose,
  onImport,
}: ScanLibrariesModalProps) {
  const t = STRINGS[lang];
  const [loading, setLoading] = useState(true);
  const [importing, setImporting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [discovered, setDiscovered] = useState<DiscoveredGame[]>([]);
  const [selectedPaths, setSelectedPaths] = useState<Set<string>>(new Set());
  const [search, setSearch] = useState("");
  const [sourceFilter, setSourceFilter] = useState<string>("ALL");

  const existingSet = useMemo(
    () => new Set(existingPaths.map(normPath)),
    [existingPaths]
  );

  const runScan = async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await scanGameLibraries();
      setDiscovered(list);
      // Pre-select all newly discovered games (not already in library)
      const initial = new Set<string>();
      for (const g of list) {
        const key = normPath(g.install_dir);
        if (!existingSet.has(key)) {
          initial.add(key);
        }
      }
      setSelectedPaths(initial);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void runScan();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !importing) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose, importing]);

  const availableSources = useMemo(() => {
    const set = new Set<string>();
    discovered.forEach((g) => set.add(g.source));
    return Array.from(set);
  }, [discovered]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return discovered.filter((g) => {
      if (sourceFilter !== "ALL" && g.source !== sourceFilter) return false;
      if (!q) return true;
      return (
        g.name.toLowerCase().includes(q) ||
        g.install_dir.toLowerCase().includes(q) ||
        g.source.toLowerCase().includes(q)
      );
    });
  }, [discovered, search, sourceFilter]);

  const alreadyAddedCount = useMemo(
    () => discovered.filter((g) => existingSet.has(normPath(g.install_dir))).length,
    [discovered, existingSet]
  );

  const toggleItem = (installDir: string) => {
    const key = normPath(installDir);
    if (existingSet.has(key)) return;
    setSelectedPaths((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };

  const handleSelectAllNew = () => {
    const next = new Set(selectedPaths);
    for (const g of discovered) {
      const key = normPath(g.install_dir);
      if (!existingSet.has(key)) next.add(key);
    }
    setSelectedPaths(next);
  };

  const handleDeselectAll = () => {
    setSelectedPaths(new Set());
  };

  const handleImportClick = async () => {
    const toImport = discovered.filter((g) => {
      const key = normPath(g.install_dir);
      return !existingSet.has(key) && selectedPaths.has(key);
    });
    if (toImport.length === 0) return;
    setImporting(true);
    try {
      await onImport(toImport);
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setImporting(false);
    }
  };

  const selectedCount = selectedPaths.size;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
      onClick={(e) => {
        if (e.target === e.currentTarget && !importing) onClose();
      }}
    >
      <div
        className="flex max-h-[85vh] w-full max-w-3xl flex-col overflow-hidden rounded-2xl border border-zinc-800/90 bg-[#121217] shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-start justify-between gap-4 border-b border-zinc-800/80 px-6 py-5">
          <div className="flex items-center gap-3 min-w-0">
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-cyan-500/30 bg-cyan-500/10 text-cyan-300">
              <ScanRadarIcon className="w-5 h-5" />
            </div>
            <div className="min-w-0">
              <h3 className="text-lg font-bold text-white leading-tight">
                {t.scanModalTitle}
              </h3>
              <p className="text-xs text-zinc-400 mt-0.5">{t.scanModalSubtitle}</p>
            </div>
          </div>

          <button
            type="button"
            disabled={importing}
            onClick={onClose}
            className="rounded-lg p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-white transition disabled:opacity-40"
          >
            ×
          </button>
        </div>

        {/* Toolbar */}
        {!loading && discovered.length > 0 && (
          <div className="flex flex-wrap items-center gap-2.5 border-b border-zinc-800/70 bg-[#0e0e13] px-6 py-3.5">
            <div className="relative flex-1 min-w-[180px]">
              <SearchIcon className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-zinc-500" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={t.scanModalSearchPlaceholder}
                className="h-9 w-full rounded-lg border border-zinc-800 bg-[#141418] pl-9 pr-3 text-xs text-zinc-100 placeholder:text-zinc-500 outline-none focus:border-cyan-500/60"
              />
            </div>

            {availableSources.length > 1 && (
              <div className="flex items-center gap-1">
                <button
                  type="button"
                  onClick={() => setSourceFilter("ALL")}
                  className={`rounded-lg px-2.5 py-1.5 text-xs font-semibold transition ${
                    sourceFilter === "ALL"
                      ? "bg-cyan-500/20 text-cyan-300 border border-cyan-500/40"
                      : "border border-zinc-800 bg-[#141418] text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  All
                </button>
                {availableSources.map((src) => (
                  <button
                    key={src}
                    type="button"
                    onClick={() => setSourceFilter(src)}
                    className={`rounded-lg px-2.5 py-1.5 text-xs font-semibold transition ${
                      sourceFilter === src
                        ? "bg-cyan-500/20 text-cyan-300 border border-cyan-500/40"
                        : "border border-zinc-800 bg-[#141418] text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    {src}
                  </button>
                ))}
              </div>
            )}

            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={handleSelectAllNew}
                className="rounded-lg border border-zinc-800 bg-[#141418] px-2.5 py-1.5 text-xs font-medium text-zinc-300 hover:border-cyan-500/40 hover:text-cyan-300 transition"
              >
                {t.scanModalSelectAllNew}
              </button>
              <button
                type="button"
                onClick={handleDeselectAll}
                className="rounded-lg border border-zinc-800 bg-[#141418] px-2.5 py-1.5 text-xs font-medium text-zinc-400 hover:text-zinc-200 transition"
              >
                {t.scanModalDeselectAll}
              </button>
            </div>
          </div>
        )}

        {/* Body */}
        <div className="flex-1 overflow-y-auto px-6 py-4">
          {error && (
            <div className="mb-4 rounded-xl border border-red-500/40 bg-red-500/10 px-4 py-3 text-xs text-red-200">
              {error}
            </div>
          )}

          {loading ? (
            <div className="flex flex-col items-center justify-center gap-3 py-16 text-zinc-400">
              <div className="h-8 w-8 animate-spin rounded-full border-2 border-zinc-700 border-t-cyan-400" />
              <div className="text-sm font-medium">{t.scanModalScanning}</div>
            </div>
          ) : discovered.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-2 py-16 text-center text-sm text-zinc-400">
              <p>{t.scanModalEmpty}</p>
            </div>
          ) : filtered.length === 0 ? (
            <div className="py-12 text-center text-sm text-zinc-500">
              {t.noSearchMatches}
            </div>
          ) : (
            <div className="space-y-2">
              {filtered.map((g) => {
                const key = normPath(g.install_dir);
                const alreadyAdded = existingSet.has(key);
                const checked = alreadyAdded || selectedPaths.has(key);
                const badgeClass =
                  SOURCE_BADGE_STYLES[g.source] ??
                  "border-zinc-700 bg-zinc-800 text-zinc-300";

                return (
                  <label
                    key={key}
                    className={`flex items-center justify-between gap-3 rounded-xl border px-4 py-3 transition ${
                      alreadyAdded
                        ? "border-zinc-800/60 bg-zinc-900/35 opacity-60 cursor-default"
                        : checked
                          ? "border-cyan-500/40 bg-cyan-500/10 cursor-pointer"
                          : "border-zinc-800/80 bg-[#15151b] hover:border-zinc-700 cursor-pointer"
                    }`}
                  >
                    <div className="flex items-center gap-3.5 min-w-0">
                      <input
                        type="checkbox"
                        checked={checked}
                        disabled={alreadyAdded || importing}
                        onChange={() => toggleItem(g.install_dir)}
                        className="h-4 w-4 shrink-0 rounded accent-cyan-400"
                      />
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="truncate text-sm font-semibold text-zinc-100">
                            {g.name}
                          </span>
                          <span
                            className={`rounded-md border px-1.5 py-0.5 text-[10px] font-semibold ${badgeClass}`}
                          >
                            {g.source}
                          </span>
                          {g.cover_path && (
                            <span className="rounded-md border border-emerald-500/30 bg-emerald-500/10 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
                              ✓ {t.scanModalCoverFound}
                            </span>
                          )}
                        </div>
                        <div
                          title={g.install_dir}
                          className="truncate font-mono text-[11px] text-zinc-500 mt-0.5"
                        >
                          {g.install_dir}
                        </div>
                      </div>
                    </div>

                    {alreadyAdded && (
                      <span className="shrink-0 rounded-full border border-zinc-700 bg-zinc-800/80 px-2.5 py-0.5 text-[11px] font-medium text-zinc-400">
                        {t.scanModalAlreadyAdded}
                      </span>
                    )}
                  </label>
                );
              })}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-zinc-800/80 bg-[#0e0e13] px-6 py-4">
          <div className="text-xs text-zinc-400">
            {!loading && t.scanModalFoundCount(discovered.length, alreadyAddedCount)}
          </div>

          <div className="flex items-center gap-2.5">
            <button
              type="button"
              disabled={loading || importing}
              onClick={() => void runScan()}
              className="rounded-xl border border-zinc-700 bg-[#141418] px-4 py-2 text-xs font-semibold text-zinc-300 hover:border-cyan-500/50 hover:text-cyan-300 transition disabled:opacity-50"
            >
              {t.scanModalRescan}
            </button>
            <button
              type="button"
              disabled={importing}
              onClick={onClose}
              className="rounded-xl border border-zinc-800 bg-[#141418] px-4 py-2 text-xs font-semibold text-zinc-400 hover:text-zinc-100 transition disabled:opacity-50"
            >
              {t.close}
            </button>
            <button
              type="button"
              disabled={loading || importing || selectedCount === 0}
              onClick={() => void handleImportClick()}
              className="rounded-xl bg-gradient-to-r from-sky-500 to-cyan-400 px-5 py-2 text-xs font-bold text-zinc-950 shadow-md shadow-cyan-500/20 hover:brightness-110 transition disabled:opacity-45"
            >
              {importing
                ? t.scanModalImporting
                : t.scanModalImportBtn(selectedCount)}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
