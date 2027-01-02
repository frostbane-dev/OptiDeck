import { useState } from "react";
import { relaunch } from "@tauri-apps/plugin-process";
import type { Update } from "@tauri-apps/plugin-updater";
import { STRINGS, type Lang } from "../i18n";

interface AppUpdateBannerProps {
  lang: Lang;
  update: Update;
  onDismiss: () => void;
  onLog?: (level: "info" | "warn" | "error", message: string) => void;
}

export function AppUpdateBanner({
  lang,
  update,
  onDismiss,
  onLog,
}: AppUpdateBannerProps) {
  const t = STRINGS[lang];
  const [phase, setPhase] = useState<"idle" | "downloading" | "installing">("idle");
  const [progressPct, setProgressPct] = useState<number | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const handleInstallNow = async () => {
    setErrorMsg(null);
    setPhase("downloading");
    setProgressPct(null);

    let totalBytes = 0;
    let downloadedBytes = 0;

    try {
      onLog?.("info", `${t.appUpdateDownloading(null)} (OptiDeck v${update.version})`);
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") {
          totalBytes = event.data.contentLength ?? 0;
          downloadedBytes = 0;
          setProgressPct(totalBytes > 0 ? 0 : null);
        } else if (event.event === "Progress") {
          downloadedBytes += event.data.chunkLength;
          if (totalBytes > 0) {
            setProgressPct(
              Math.min(100, Math.round((downloadedBytes / totalBytes) * 100))
            );
          }
        } else if (event.event === "Finished") {
          setPhase("installing");
          setProgressPct(100);
        }
      });

      setPhase("installing");
      try {
        await relaunch();
      } finally {
        setPhase("idle");
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErrorMsg(msg);
      setPhase("idle");
      onLog?.("error", t.appUpdateError(msg));
    }
  };

  const busy = phase !== "idle";

  return (
    <div className="shrink-0 border-b border-cyan-500/25 bg-cyan-950/35 px-5 py-2.5 text-sm text-zinc-100">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5 min-w-0">
          <span className="h-2 w-2 shrink-0 rounded-full bg-cyan-400 animate-pulse" />
          <span className="truncate font-medium text-cyan-100">
            {t.appUpdateAvailable(update.version)}
          </span>
          {errorMsg && (
            <span
              className="truncate text-xs text-red-300"
              title={errorMsg}
            >
              · {t.appUpdateError(errorMsg)}
            </span>
          )}
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            disabled={busy}
            onClick={() => void handleInstallNow()}
            className="rounded-lg bg-cyan-500 px-3 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-cyan-400 transition disabled:opacity-60 disabled:cursor-wait"
          >
            {phase === "downloading"
              ? t.appUpdateDownloading(progressPct)
              : phase === "installing"
                ? t.appUpdateInstalling
                : t.appUpdateNowBtn}
          </button>

          {!busy && (
            <button
              type="button"
              onClick={onDismiss}
              title={t.appUpdateDismissTip}
              aria-label={t.appUpdateDismissTip}
              className="rounded-lg px-2 py-1 text-xs font-semibold text-zinc-400 hover:bg-zinc-800/80 hover:text-zinc-200 transition"
            >
              ×
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
