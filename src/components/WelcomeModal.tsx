import { useState } from "react";
import { STRINGS, type Lang } from "../i18n";
import { OptiLogo } from "./Icons";

interface WelcomeModalProps {
  lang: Lang;
  initialDontShow: boolean;
  onClose: (dontShowAgain: boolean) => void;
}

export function WelcomeModal({
  lang,
  initialDontShow,
  onClose,
}: WelcomeModalProps) {
  const t = STRINGS[lang];
  const [dontShow, setDontShow] = useState(initialDontShow);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-6 backdrop-blur-sm">
      <div className="w-full max-w-xl overflow-hidden rounded-3xl border border-zinc-800 bg-[#121217] shadow-2xl">
        {/* Cabecera */}
        <div className="flex items-start justify-between gap-4 border-b border-zinc-800/80 px-6 py-5">
          <div className="flex items-center gap-3.5">
            <OptiLogo className="h-10 w-10 shrink-0" />
            <div>
              <h2 className="text-xl font-bold tracking-tight text-white">
                {t.welcomeTitle}
              </h2>
              <p className="mt-0.5 text-sm text-zinc-400">{t.welcomeSubtitle}</p>
            </div>
          </div>
          <button
            type="button"
            onClick={() => onClose(dontShow)}
            className="flex h-8 w-8 items-center justify-center rounded-full text-lg text-zinc-400 hover:bg-zinc-800 hover:text-white transition"
          >
            ×
          </button>
        </div>

        {/* 3 Pasos */}
        <div className="space-y-3.5 px-6 py-5">
          <div className="rounded-2xl border border-zinc-800/90 bg-[#18181f] p-4">
            <div className="text-sm font-bold text-cyan-300">
              {t.welcomeStep1Title}
            </div>
            <p className="mt-1 text-sm leading-relaxed text-zinc-300">
              {t.welcomeStep1Body}
            </p>
          </div>

          <div className="rounded-2xl border border-zinc-800/90 bg-[#18181f] p-4">
            <div className="text-sm font-bold text-cyan-300">
              {t.welcomeStep2Title}
            </div>
            <p className="mt-1 text-sm leading-relaxed text-zinc-300">
              {t.welcomeStep2Body}
            </p>
          </div>

          <div className="rounded-2xl border border-zinc-800/90 bg-[#18181f] p-4">
            <div className="text-sm font-bold text-cyan-300">
              {t.welcomeStep3Title}
            </div>
            <p className="mt-1 text-sm leading-relaxed text-zinc-300">
              {t.welcomeStep3Body}
            </p>
          </div>
        </div>

        {/* Pie */}
        <div className="flex flex-wrap items-center justify-between gap-4 border-t border-zinc-800/80 bg-[#0e0e13] px-6 py-4">
          <label className="flex items-center gap-2.5 text-sm text-zinc-300 cursor-pointer">
            <input
              type="checkbox"
              checked={dontShow}
              onChange={(e) => setDontShow(e.target.checked)}
              className="h-4 w-4 accent-cyan-400 rounded"
            />
            {t.welcomeDontShow}
          </label>

          <button
            type="button"
            onClick={() => onClose(dontShow)}
            className="rounded-xl bg-gradient-to-r from-sky-500 to-cyan-400 px-6 py-2.5 text-sm font-semibold text-zinc-950 shadow-sm shadow-cyan-500/20 hover:brightness-110 transition"
          >
            {t.welcomeDone}
          </button>
        </div>
      </div>
    </div>
  );
}
