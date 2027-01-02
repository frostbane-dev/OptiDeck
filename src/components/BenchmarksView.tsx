import { useMemo, useRef, useState } from "react";
import { STRINGS, type Lang } from "../i18n";
import { parseBenchmarkFile } from "../lib/benchmarkParser";
import type { BenchmarkRun } from "../types/catalog";
import { ChartIcon, TrashIcon } from "./Icons";

interface BenchmarksViewProps {
  lang: Lang;
  runs: BenchmarkRun[];
  onAddRuns: (newRuns: BenchmarkRun[]) => void;
  onRenameRun: (id: string, label: string) => void;
  onRemoveRun: (id: string) => void;
  onClearAll: () => void;
}

function formatDeltaPct(val: number, base: number, lowerIsBetter = false): string | null {
  if (!Number.isFinite(base) || base <= 0) return null;
  const pct = ((val - base) / base) * 100;
  if (Math.abs(pct) < 0.05) return "0.0%";
  const adjusted = lowerIsBetter && pct !== 0 ? -pct : pct;
  const sign = adjusted > 0 ? "+" : "";
  return `${sign}${adjusted.toFixed(1)}%`;
}

function isDeltaPositive(val: number, base: number, lowerIsBetter = false): boolean {
  return lowerIsBetter ? val < base : val > base;
}

export function BenchmarksView({
  lang,
  runs,
  onAddRuns,
  onRenameRun,
  onRemoveRun,
  onClearAll,
}: BenchmarksViewProps) {
  const t = STRINGS[lang];
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [baselineId, setBaselineId] = useState<string | null>(null);
  const [errors, setErrors] = useState<string[]>([]);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editDraft, setEditDraft] = useState("");

  const effectiveBaseline = useMemo(() => {
    if (runs.length === 0) return null;
    return runs.find((r) => r.id === baselineId) ?? runs[0];
  }, [runs, baselineId]);

  const bestMetrics = useMemo(() => {
    if (runs.length === 0) {
      return {
        avgFps: 0,
        low1Fps: 0,
        low01Fps: 0,
        bestAvgFrametimeMs: null as number | null,
      };
    }
    const validAvgFts = runs
      .map((r) => r.avgFrametimeMs)
      .filter((ms) => Number.isFinite(ms) && ms > 0);
    return {
      avgFps: Math.max(...runs.map((r) => r.avgFps)),
      low1Fps: Math.max(...runs.map((r) => r.low1Fps)),
      low01Fps: Math.max(...runs.map((r) => r.low01Fps)),
      bestAvgFrametimeMs:
        validAvgFts.length > 0 ? Math.min(...validAvgFts) : null,
    };
  }, [runs]);

  const handleFilesSelected = async (files: FileList | null) => {
    if (!files || files.length === 0) return;
    const imported: BenchmarkRun[] = [];
    const nextErrors: string[] = [];

    for (const file of Array.from(files)) {
      try {
        const text = await file.text();
        const run = parseBenchmarkFile(file.name, text);
        imported.push(run);
      } catch (e) {
        nextErrors.push(
          t.benchImportError(
            file.name,
            e instanceof Error ? e.message : String(e)
          )
        );
      }
    }

    if (imported.length > 0) {
      onAddRuns(imported);
    }
    setErrors(nextErrors);
    if (fileInputRef.current) {
      fileInputRef.current.value = "";
    }
  };

  return (
    <div className="flex h-full flex-col overflow-y-auto px-8 py-7 space-y-6">
      {/* Encabezado */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-2xl font-bold tracking-tight text-white">
            {t.benchTitle}
          </h2>
          <p className="text-sm text-zinc-400 mt-1">{t.benchSubtitle}</p>
        </div>

        <div className="flex items-center gap-2.5">
          <input
            ref={fileInputRef}
            type="file"
            multiple
            accept=".csv,.json,.hml,.txt"
            onChange={(e) => void handleFilesSelected(e.target.files)}
            className="hidden"
          />
          {runs.length > 0 && (
            <button
              type="button"
              onClick={onClearAll}
              className="rounded-xl border border-zinc-800 bg-[#141418] px-4 py-2.5 text-sm font-medium text-zinc-300 hover:border-red-500/45 hover:text-red-300 transition"
            >
              {t.benchClearAll}
            </button>
          )}
          <button
            type="button"
            onClick={() => fileInputRef.current?.click()}
            className="rounded-xl bg-gradient-to-r from-purple-500 to-cyan-400 px-5 py-2.5 text-sm font-semibold text-zinc-950 shadow-md shadow-purple-500/20 hover:brightness-110 transition"
          >
            {t.benchImportBtn}
          </button>
        </div>
      </div>

      {/* Errores de importación si los hubo */}
      {errors.length > 0 && (
        <div className="rounded-2xl border border-red-500/40 bg-red-500/10 px-5 py-3.5 text-xs text-red-200 space-y-1">
          {errors.map((err, i) => (
            <div key={i}>• {err}</div>
          ))}
        </div>
      )}

      {/* Estado vacío */}
      {runs.length === 0 ? (
        <button
          type="button"
          onClick={() => fileInputRef.current?.click()}
          className="flex h-64 w-full flex-col items-center justify-center gap-3 rounded-3xl border-2 border-dashed border-zinc-800 bg-[#141418] hover:border-purple-500/50 transition"
        >
          <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-zinc-900 border border-zinc-800 text-purple-400">
            <ChartIcon className="w-7 h-7" />
          </div>
          <div className="text-base font-semibold text-zinc-100">
            {t.benchEmptyTitle}
          </div>
          <div className="max-w-lg text-center text-sm text-zinc-500 px-4">
            {t.benchEmptySub}
          </div>
        </button>
      ) : (
        <>
          {/* Tarjetas lado a lado con barras visuales */}
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            {runs.map((run) => {
              const isBase = effectiveBaseline?.id === run.id;
              const barWidth =
                bestMetrics.avgFps > 0
                  ? Math.max(8, Math.round((run.avgFps / bestMetrics.avgFps) * 100))
                  : 100;
              const avgDelta =
                effectiveBaseline && !isBase
                  ? formatDeltaPct(run.avgFps, effectiveBaseline.avgFps)
                  : null;
              const avgBetter =
                effectiveBaseline && !isBase
                  ? isDeltaPositive(run.avgFps, effectiveBaseline.avgFps)
                  : false;

              return (
                <div
                  key={run.id}
                  className={`rounded-2xl border p-5 space-y-4 transition ${
                    isBase
                      ? "border-purple-500/50 bg-gradient-to-br from-[#171422] to-[#121218]"
                      : "border-zinc-800/90 bg-[#141418]"
                  }`}
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0 flex-1">
                      {editingId === run.id ? (
                        <div className="flex items-center gap-1.5">
                          <input
                            type="text"
                            value={editDraft}
                            onChange={(e) => setEditDraft(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === "Enter" && editDraft.trim()) {
                                onRenameRun(run.id, editDraft.trim());
                                setEditingId(null);
                              } else if (e.key === "Escape") {
                                setEditingId(null);
                              }
                            }}
                            autoFocus
                            className="h-7 flex-1 rounded-lg border border-purple-500/50 bg-[#0c0c0f] px-2 text-sm text-zinc-100 outline-none"
                          />
                          <button
                            type="button"
                            onClick={() => {
                              if (editDraft.trim()) {
                                onRenameRun(run.id, editDraft.trim());
                              }
                              setEditingId(null);
                            }}
                            className="rounded-md bg-purple-500/20 px-2 py-1 text-xs font-semibold text-purple-200"
                          >
                            OK
                          </button>
                        </div>
                      ) : (
                        <div className="flex items-center gap-2">
                          <h3
                            title={run.fileName}
                            className="truncate text-base font-bold text-white"
                          >
                            {run.label}
                          </h3>
                          <button
                            type="button"
                            title={t.benchRenameTip}
                            onClick={() => {
                              setEditingId(run.id);
                              setEditDraft(run.label);
                            }}
                            className="text-xs text-zinc-500 hover:text-purple-300 transition"
                          >
                            ✎
                          </button>
                        </div>
                      )}
                      <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-zinc-500">
                        <span className="rounded-md border border-zinc-700/80 bg-[#0c0c0f] px-2 py-0.5 font-mono text-zinc-300">
                          {run.source}
                        </span>
                        <span>{t.benchSamples(run.samples)}</span>
                      </div>
                    </div>

                    <div className="flex items-center gap-1.5 shrink-0">
                      {isBase ? (
                        <span className="rounded-lg border border-purple-400/50 bg-purple-500/20 px-2.5 py-1 text-[11px] font-bold text-purple-200">
                          {t.benchBaseline}
                        </span>
                      ) : (
                        <button
                          type="button"
                          onClick={() => setBaselineId(run.id)}
                          className="rounded-lg border border-zinc-800 bg-[#0c0c0f] px-2.5 py-1 text-[11px] font-medium text-zinc-400 hover:border-purple-500/45 hover:text-purple-200 transition"
                        >
                          {t.benchSetBaseline}
                        </button>
                      )}
                      <button
                        type="button"
                        title={t.benchRemoveTip}
                        onClick={() => onRemoveRun(run.id)}
                        className="flex h-7 w-7 items-center justify-center rounded-lg border border-zinc-800 bg-[#0c0c0f] text-zinc-400 hover:border-red-500/50 hover:text-red-300 transition"
                      >
                        <TrashIcon className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>

                  {/* Barra visual de FPS promedio */}
                  <div className="space-y-1.5">
                    <div className="flex items-baseline justify-between">
                      <span className="text-xs font-medium text-zinc-400">
                        {t.benchAvgFps}
                      </span>
                      <div className="flex items-baseline gap-2">
                        <span className="font-mono text-xl font-bold text-white">
                          {run.avgFps.toFixed(1)}
                        </span>
                        <span className="text-xs text-zinc-500">FPS</span>
                        {avgDelta && (
                          <span
                            className={`rounded-md px-1.5 py-0.5 font-mono text-[11px] font-semibold ${
                              avgBetter
                                ? "bg-emerald-500/15 text-emerald-300"
                                : "bg-amber-500/15 text-amber-300"
                            }`}
                          >
                            {avgDelta}
                          </span>
                        )}
                      </div>
                    </div>
                    <div className="h-2 w-full overflow-hidden rounded-full bg-zinc-900">
                      <div
                        style={{ width: `${barWidth}%` }}
                        className="h-full rounded-full bg-gradient-to-r from-purple-500 to-cyan-400 transition-all"
                      />
                    </div>
                  </div>

                  {/* Métricas secundarias */}
                  <div className="grid grid-cols-3 gap-2 border-t border-zinc-800/70 pt-3 text-center">
                    <div className="rounded-xl bg-[#0c0c0f] px-2 py-2">
                      <div className="text-[10px] uppercase tracking-wider text-zinc-500">
                        {t.benchLow1}
                      </div>
                      <div className="mt-0.5 font-mono text-sm font-bold text-zinc-100">
                        {run.low1Fps.toFixed(1)}
                      </div>
                    </div>
                    <div className="rounded-xl bg-[#0c0c0f] px-2 py-2">
                      <div className="text-[10px] uppercase tracking-wider text-zinc-500">
                        {t.benchLow01}
                      </div>
                      <div className="mt-0.5 font-mono text-sm font-bold text-zinc-100">
                        {run.low01Fps.toFixed(1)}
                      </div>
                    </div>
                    <div className="rounded-xl bg-[#0c0c0f] px-2 py-2">
                      <div className="text-[10px] uppercase tracking-wider text-zinc-500">
                        Frametime
                      </div>
                      <div className="mt-0.5 font-mono text-sm font-bold text-cyan-300">
                        {run.avgFrametimeMs.toFixed(2)} ms
                      </div>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>

          {/* Tabla comparativa directa lado a lado */}
          <div className="overflow-x-auto rounded-2xl border border-zinc-800/90 bg-[#141418]">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-zinc-800/80 text-xs uppercase tracking-wider text-zinc-400">
                  <th className="px-5 py-3.5">{t.benchMetricCol}</th>
                  {runs.map((run) => (
                    <th key={run.id} className="px-5 py-3.5 font-semibold text-zinc-200">
                      <div className="flex items-center gap-2">
                        <span className="truncate max-w-[180px]">{run.label}</span>
                        {effectiveBaseline?.id === run.id && (
                          <span className="rounded bg-purple-500/20 px-1.5 py-0.5 text-[10px] font-bold text-purple-300">
                            {t.benchBaseline}
                          </span>
                        )}
                      </div>
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-800/60 font-mono text-xs">
                <tr>
                  <td className="px-5 py-3 font-sans font-semibold text-zinc-300">
                    {t.benchAvgFps}
                  </td>
                  {runs.map((run) => {
                    const isBest =
                      runs.length > 1 && Math.abs(run.avgFps - bestMetrics.avgFps) < 0.05;
                    const delta =
                      effectiveBaseline && effectiveBaseline.id !== run.id
                        ? formatDeltaPct(run.avgFps, effectiveBaseline.avgFps)
                        : null;
                    return (
                      <td key={run.id} className="px-5 py-3 text-zinc-100">
                        <span className={isBest ? "font-bold text-emerald-300" : ""}>
                          {run.avgFps.toFixed(1)} FPS
                        </span>
                        {delta && (
                          <span className="ml-2 text-[11px] text-zinc-400">({delta})</span>
                        )}
                      </td>
                    );
                  })}
                </tr>
                <tr>
                  <td className="px-5 py-3 font-sans font-semibold text-zinc-300">
                    {t.benchLow1}
                  </td>
                  {runs.map((run) => {
                    const isBest =
                      runs.length > 1 && Math.abs(run.low1Fps - bestMetrics.low1Fps) < 0.05;
                    const delta =
                      effectiveBaseline && effectiveBaseline.id !== run.id
                        ? formatDeltaPct(run.low1Fps, effectiveBaseline.low1Fps)
                        : null;
                    return (
                      <td key={run.id} className="px-5 py-3 text-zinc-100">
                        <span className={isBest ? "font-bold text-emerald-300" : ""}>
                          {run.low1Fps.toFixed(1)} FPS
                        </span>
                        {delta && (
                          <span className="ml-2 text-[11px] text-zinc-400">({delta})</span>
                        )}
                      </td>
                    );
                  })}
                </tr>
                <tr>
                  <td className="px-5 py-3 font-sans font-semibold text-zinc-300">
                    {t.benchLow01}
                  </td>
                  {runs.map((run) => {
                    const isBest =
                      runs.length > 1 && Math.abs(run.low01Fps - bestMetrics.low01Fps) < 0.05;
                    const delta =
                      effectiveBaseline && effectiveBaseline.id !== run.id
                        ? formatDeltaPct(run.low01Fps, effectiveBaseline.low01Fps)
                        : null;
                    return (
                      <td key={run.id} className="px-5 py-3 text-zinc-100">
                        <span className={isBest ? "font-bold text-emerald-300" : ""}>
                          {run.low01Fps.toFixed(1)} FPS
                        </span>
                        {delta && (
                          <span className="ml-2 text-[11px] text-zinc-400">({delta})</span>
                        )}
                      </td>
                    );
                  })}
                </tr>
                <tr>
                  <td className="px-5 py-3 font-sans font-semibold text-zinc-300">
                    {t.benchFrametime}
                  </td>
                  {runs.map((run) => {
                    const isBest =
                      runs.length > 1 &&
                      bestMetrics.bestAvgFrametimeMs !== null &&
                      Math.abs(run.avgFrametimeMs - bestMetrics.bestAvgFrametimeMs) < 0.02;
                    const delta =
                      effectiveBaseline && effectiveBaseline.id !== run.id
                        ? formatDeltaPct(
                            run.avgFrametimeMs,
                            effectiveBaseline.avgFrametimeMs,
                            true
                          )
                        : null;
                    return (
                      <td key={run.id} className="px-5 py-3 text-cyan-300">
                        <span className={isBest ? "font-bold text-emerald-300" : ""}>
                          {run.avgFrametimeMs.toFixed(2)} ms
                        </span>
                        {delta && (
                          <span className="ml-2 text-[11px] text-zinc-400">({delta})</span>
                        )}
                      </td>
                    );
                  })}
                </tr>
              </tbody>
            </table>
          </div>
        </>
      )}
    </div>
  );
}
