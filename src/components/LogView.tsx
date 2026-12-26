import { useEffect, useRef, useState } from "react";
import { formatLogMessage, STRINGS, type Lang } from "../i18n";
import type { LogLine } from "../types/catalog";

interface LogViewProps {
  lang: Lang;
  logs: LogLine[];
  onClear: () => void;
}

const LEVEL_COLOR: Record<LogLine["level"], string> = {
  info: "text-zinc-300",
  success: "text-emerald-400",
  warn: "text-amber-400",
  error: "text-red-400",
};

const LEVEL_TAG: Record<LogLine["level"], string> = {
  info: "INFO",
  success: "OK  ",
  warn: "WARN",
  error: "ERR ",
};

export function LogView({ lang, logs, onClear }: LogViewProps) {
  const t = STRINGS[lang];
  const [copied, setCopied] = useState(false);
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [logs]);

  const handleCopy = async () => {
    const text = logs
      .map(
        (l) =>
          `[${l.time}] [${l.level.toUpperCase()}] ${formatLogMessage(lang, l)}`
      )
      .join("\n");
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="flex h-full flex-col">
      <div className="shrink-0 border-b border-zinc-800/80 bg-[#111115] px-8 py-5 flex items-center justify-between gap-4">
        <div>
          <h2 className="text-2xl font-bold tracking-tight text-white">
            {t.logTitle}
          </h2>
          <p className="text-sm text-zinc-400 mt-0.5">{t.logSubtitle}</p>
        </div>
        <div className="flex items-center gap-2.5">
          <button
            type="button"
            disabled={logs.length === 0}
            onClick={handleCopy}
            className="rounded-xl border border-zinc-800 bg-[#141418] px-4 py-2 text-sm font-medium text-zinc-200 hover:border-cyan-500/45 hover:text-cyan-300 transition disabled:opacity-40"
          >
            {copied ? t.copied : t.copyAll}
          </button>
          <button
            type="button"
            disabled={logs.length === 0}
            onClick={onClear}
            className="rounded-xl border border-zinc-800 bg-[#141418] px-4 py-2 text-sm font-medium text-zinc-400 hover:border-red-500/45 hover:text-red-300 transition disabled:opacity-40"
          >
            {t.clear}
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto bg-[#0a0a0d] px-8 py-5 font-mono text-[13px] leading-relaxed">
        {logs.length === 0 ? (
          <div className="text-zinc-600">{t.noLogs}</div>
        ) : (
          logs.map((line, i) => (
            <div key={i} className="flex gap-3 py-0.5">
              <span className="shrink-0 text-zinc-600">{line.time}</span>
              <span className={`shrink-0 font-semibold ${LEVEL_COLOR[line.level]}`}>
                {LEVEL_TAG[line.level]}
              </span>
              <span className={`${LEVEL_COLOR[line.level]} break-all`}>
                {formatLogMessage(lang, line)}
              </span>
            </div>
          ))
        )}
        <div ref={endRef} />
      </div>
    </div>
  );
}
