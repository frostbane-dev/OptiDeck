import { useCallback, useEffect, useMemo, useState } from "react";
import { STRINGS, type Lang } from "../i18n";
import { readOptiScalerLog } from "../lib/tauri";
import type { OptiScalerLogPayload } from "../types/catalog";
import { FileTextIcon, SearchIcon } from "./Icons";

interface OptiScalerLogModalProps {
  lang: Lang;
  gameTitle: string;
  targetDir: string;
  onClose: () => void;
}

const KEYWORD_FILTERS = ["ERR", "WARN", "DLSS", "FG"] as const;
type KeywordFilter = (typeof KEYWORD_FILTERS)[number];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  return `${(kb / 1024).toFixed(2)} MB`;
}

function classifyLineColor(line: string): string {
  const upper = line.toUpperCase();
  if (upper.includes("ERR") || upper.includes("FAIL") || upper.includes("CRITICAL")) {
    return "text-red-300 bg-red-500/10";
  }
  if (upper.includes("WARN")) {
    return "text-amber-300 bg-amber-500/10";
  }
  if (upper.includes("DLSS") || upper.includes("XESS") || upper.includes("FSR")) {
    return "text-cyan-300";
  }
  if (upper.includes("FG") || upper.includes("FRAMEGEN") || upper.includes("FRAME GEN")) {
    return "text-purple-300";
  }
  return "text-zinc-300";
}

export function OptiScalerLogModal({
  lang,
  gameTitle,
  targetDir,
  onClose,
}: OptiScalerLogModalProps) {
  const t = STRINGS[lang];
  const [loading, setLoading] = useState(true);
  const [payload, setPayload] = useState<OptiScalerLogPayload | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [autoRefresh, setAutoRefresh] = useState(false);
  const [activeKeywords, setActiveKeywords] = useState<KeywordFilter[]>([]);
  const [search, setSearch] = useState("");
  const [copied, setCopied] = useState(false);

  const fetchLog = useCallback(
    async (silent = false) => {
      if (!silent) setLoading(true);
      setError(null);
      try {
        const res = await readOptiScalerLog(targetDir);
        setPayload(res);
      } catch (e) {
        setError(String(e));
      } finally {
        if (!silent) setLoading(false);
      }
    },
    [targetDir]
  );

  useEffect(() => {
    void fetchLog(false);
  }, [fetchLog]);

  useEffect(() => {
    if (!autoRefresh) return;
    const id = window.setInterval(() => {
      void fetchLog(true);
    }, 2000);
    return () => window.clearInterval(id);
  }, [autoRefresh, fetchLog]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const allLines = useMemo(() => {
    if (!payload?.exists || !payload.content) return [];
    return payload.content.split(/\r?\n/);
  }, [payload]);

  const filteredLines = useMemo(() => {
    const q = search.trim().toLowerCase();
    return allLines.filter((line) => {
      if (activeKeywords.length > 0) {
        const upper = line.toUpperCase();
        const matchesKeyword = activeKeywords.some((kw) => upper.includes(kw));
        if (!matchesKeyword) return false;
      }
      if (q && !line.toLowerCase().includes(q)) return false;
      return true;
    });
  }, [allLines, activeKeywords, search]);

  const toggleKeyword = (kw: KeywordFilter) => {
    setActiveKeywords((prev) =>
      prev.includes(kw) ? prev.filter((x) => x !== kw) : [...prev, kw]
    );
  };

  const handleCopy = async () => {
    if (!payload?.exists) return;
    const text =
      activeKeywords.length > 0 || search.trim()
        ? filteredLines.join("\n")
        : payload.content;
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // Ignorar si el portapapeles no está disponible
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="flex h-[82vh] w-full max-w-4xl flex-col overflow-hidden rounded-2xl border border-zinc-800/90 bg-[#111116] shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-start justify-between gap-4 border-b border-zinc-800/80 px-6 py-4">
          <div className="flex items-center gap-3 min-w-0">
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-cyan-500/30 bg-cyan-500/10 text-cyan-300">
              <FileTextIcon className="w-5 h-5" />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2.5">
                <h3 className="truncate text-base font-bold text-white">
                  {t.logModalTitle} — {gameTitle}
                </h3>
                {payload?.exists && (
                  <span className="shrink-0 rounded-full border border-zinc-700 bg-zinc-900 px-2.5 py-0.5 font-mono text-[11px] text-zinc-300">
                    {formatBytes(payload.size_bytes)}
                  </span>
                )}
              </div>
              <p
                title={payload?.log_path ?? targetDir}
                className="truncate font-mono text-[11px] text-zinc-500 mt-0.5"
              >
                {payload?.log_path ?? targetDir}
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-white transition"
          >
            ×
          </button>
        </div>

        {/* Controls Bar */}
        <div className="flex flex-wrap items-center justify-between gap-2.5 border-b border-zinc-800/70 bg-[#0d0d12] px-6 py-3">
          {/* Quick keyword pills + search */}
          <div className="flex flex-wrap items-center gap-2">
            {KEYWORD_FILTERS.map((kw) => {
              const active = activeKeywords.includes(kw);
              const activeStyle =
                kw === "ERR"
                  ? "border-red-500/50 bg-red-500/20 text-red-200"
                  : kw === "WARN"
                    ? "border-amber-500/50 bg-amber-500/20 text-amber-200"
                    : kw === "DLSS"
                      ? "border-cyan-500/50 bg-cyan-500/20 text-cyan-200"
                      : "border-purple-500/50 bg-purple-500/20 text-purple-200";
              return (
                <button
                  key={kw}
                  type="button"
                  onClick={() => toggleKeyword(kw)}
                  className={`rounded-lg border px-2.5 py-1 font-mono text-xs font-semibold transition ${
                    active
                      ? activeStyle
                      : "border-zinc-800 bg-[#14141a] text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                  }`}
                >
                  {kw}
                </button>
              );
            })}

            <div className="relative min-w-[180px]">
              <SearchIcon className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-zinc-500" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={t.logModalSearchPlaceholder}
                className="h-8 w-full rounded-lg border border-zinc-800 bg-[#14141a] pl-8 pr-2.5 text-xs text-zinc-100 placeholder:text-zinc-500 outline-none focus:border-cyan-500/60"
              />
            </div>
          </div>

          {/* Right actions: Auto-refresh, Refresh, Copy */}
          <div className="flex items-center gap-2">
            <label className="flex items-center gap-2 rounded-lg border border-zinc-800 bg-[#14141a] px-2.5 py-1.5 text-xs text-zinc-300 cursor-pointer select-none">
              <input
                type="checkbox"
                checked={autoRefresh}
                onChange={(e) => setAutoRefresh(e.target.checked)}
                className="h-3.5 w-3.5 accent-cyan-400 rounded"
              />
              <span className="flex items-center gap-1.5">
                {autoRefresh && (
                  <span className="h-2 w-2 rounded-full bg-emerald-400 animate-pulse" />
                )}
                {t.logModalAutoRefresh}
              </span>
            </label>

            <button
              type="button"
              onClick={() => void fetchLog(false)}
              className="rounded-lg border border-zinc-800 bg-[#14141a] px-3 py-1.5 text-xs font-semibold text-zinc-300 hover:border-cyan-500/50 hover:text-cyan-300 transition"
            >
              {t.logModalRefresh}
            </button>

            <button
              type="button"
              disabled={!payload?.exists}
              onClick={() => void handleCopy()}
              className="rounded-lg border border-cyan-500/35 bg-cyan-500/15 px-3 py-1.5 text-xs font-semibold text-cyan-200 hover:bg-cyan-500/25 transition disabled:opacity-40"
            >
              {copied ? t.logModalCopied : t.logModalCopy}
            </button>
          </div>
        </div>

        {/* Content */}
        <div className="flex-1 overflow-auto bg-[#0a0a0e] p-4 font-mono text-xs leading-relaxed">
          {error ? (
            <div className="rounded-xl border border-red-500/40 bg-red-500/10 p-4 text-red-200">
              {error}
            </div>
          ) : loading ? (
            <div className="flex h-full items-center justify-center text-zinc-400">
              <div className="h-6 w-6 animate-spin rounded-full border-2 border-zinc-700 border-t-cyan-400" />
            </div>
          ) : !payload?.exists ? (
            <div className="flex h-full flex-col items-center justify-center gap-2 text-center font-sans px-6">
              <div className="flex h-12 w-12 items-center justify-center rounded-2xl border border-zinc-800 bg-zinc-900/80 text-zinc-400">
                <FileTextIcon className="w-6 h-6" />
              </div>
              <div className="text-sm font-semibold text-zinc-200 mt-1">
                {t.logModalNotFoundTitle}
              </div>
              <p className="max-w-md text-xs text-zinc-500">
                {t.logModalNotFoundBody}
              </p>
              <code className="mt-2 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 font-mono text-[11px] text-zinc-400">
                {payload?.log_path}
              </code>
            </div>
          ) : allLines.length === 0 ? (
            <div className="flex h-full items-center justify-center font-sans text-sm text-zinc-500">
              {t.logModalEmptyFile}
            </div>
          ) : filteredLines.length === 0 ? (
            <div className="flex h-full items-center justify-center font-sans text-sm text-zinc-500">
              {t.logModalNoMatches}
            </div>
          ) : (
            <div className="space-y-0.5 select-text">
              {payload.truncated && (
                <div className="mb-2 rounded-lg border border-amber-500/35 bg-amber-500/10 px-3 py-1.5 font-sans text-xs text-amber-200">
                  {t.logModalTruncated}
                </div>
              )}
              {filteredLines.map((line, i) => (
                <div
                  key={i}
                  className={`whitespace-pre-wrap break-all rounded px-2 py-0.5 ${classifyLineColor(
                    line
                  )}`}
                >
                  {line || " "}
                </div>
              ))}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex items-center justify-between border-t border-zinc-800/80 bg-[#0d0d12] px-6 py-3 text-xs text-zinc-500">
          <span>
            {payload?.exists
              ? t.logModalLinesCount(filteredLines.length, allLines.length)
              : ""}
          </span>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-zinc-800 bg-[#14141a] px-4 py-1.5 text-xs font-semibold text-zinc-300 hover:text-white transition"
          >
            {t.close}
          </button>
        </div>
      </div>
    </div>
  );
}
