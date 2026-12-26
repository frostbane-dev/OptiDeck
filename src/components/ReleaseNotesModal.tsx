import { Fragment, useEffect, type ReactNode } from "react";
import { STRINGS, type Lang } from "../i18n";

export interface ReleaseNotesTarget {
  modName: string;
  tagName: string;
  releaseNotes: string | null;
  releaseUrl: string | null;
  isOutdated: boolean;
}

interface ReleaseNotesModalProps {
  lang: Lang;
  target: ReleaseNotesTarget;
  onClose: () => void;
  onOpenExternalUrl: (url: string) => void;
}

function isSafeHttpUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw);
    return parsed.protocol === "https:" || parsed.protocol === "http:";
  } catch {
    return false;
  }
}

function trimTrailingPunctuation(url: string): { clean: string; trailing: string } {
  let clean = url;
  let trailing = "";
  while (clean.length > 0 && /[.,;:!?)]$/.test(clean)) {
    const last = clean[clean.length - 1];
    if (last === ")") {
      const opens = (clean.match(/\(/g) ?? []).length;
      const closes = (clean.match(/\)/g) ?? []).length;
      if (closes <= opens) break;
    }
    trailing = last + trailing;
    clean = clean.slice(0, -1);
  }
  return { clean, trailing };
}

function renderInline(
  text: string,
  onOpenExternalUrl: (url: string) => void,
  keyPrefix: string
): ReactNode[] {
  const nodes: ReactNode[] = [];
  const tokenRegex =
    /`([^`]+)`|\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)|\*\*([^*]+)\*\*|__([^_]+)__|\*([^*]+)\*|(https?:\/\/[^\s<>()]+)/g;

  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let idx = 0;

  while ((match = tokenRegex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      nodes.push(text.slice(lastIndex, match.index));
    }

    const key = `${keyPrefix}-i-${idx++}`;

    if (match[1] !== undefined) {
      nodes.push(
        <code
          key={key}
          className="rounded bg-zinc-800/90 px-1.5 py-0.5 font-mono text-[12px] text-cyan-200"
        >
          {match[1]}
        </code>
      );
    } else if (match[2] !== undefined && match[3] !== undefined) {
      const label = match[2];
      const url = match[3];
      if (isSafeHttpUrl(url)) {
        nodes.push(
          <a
            key={key}
            href={url}
            title={url}
            onClick={(e) => {
              e.preventDefault();
              onOpenExternalUrl(url);
            }}
            className="text-cyan-300 underline decoration-cyan-500/40 underline-offset-2 hover:text-cyan-200 hover:decoration-cyan-300 transition break-words"
          >
            {label}
          </a>
        );
      } else {
        nodes.push(label);
      }
    } else if (match[4] !== undefined || match[5] !== undefined) {
      nodes.push(
        <strong key={key} className="font-semibold text-zinc-100">
          {match[4] ?? match[5]}
        </strong>
      );
    } else if (match[6] !== undefined) {
      nodes.push(
        <em key={key} className="italic text-zinc-200">
          {match[6]}
        </em>
      );
    } else if (match[7] !== undefined) {
      const { clean, trailing } = trimTrailingPunctuation(match[7]);
      if (isSafeHttpUrl(clean)) {
        nodes.push(
          <Fragment key={key}>
            <a
              href={clean}
              title={clean}
              onClick={(e) => {
                e.preventDefault();
                onOpenExternalUrl(clean);
              }}
              className="text-cyan-300 underline decoration-cyan-500/40 underline-offset-2 hover:text-cyan-200 hover:decoration-cyan-300 transition break-all"
            >
              {clean}
            </a>
            {trailing}
          </Fragment>
        );
      } else {
        nodes.push(match[7]);
      }
    }

    lastIndex = tokenRegex.lastIndex;
  }

  if (lastIndex < text.length) {
    nodes.push(text.slice(lastIndex));
  }

  return nodes;
}

function renderMarkdown(
  raw: string,
  onOpenExternalUrl: (url: string) => void
): ReactNode[] {
  const lines = raw.replace(/\r\n/g, "\n").split("\n");
  const blocks: ReactNode[] = [];
  let i = 0;
  let blockKey = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i++;
      continue;
    }

    // Fenced code block
    if (trimmed.startsWith("```")) {
      const codeLines: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trim().startsWith("```")) {
        codeLines.push(lines[i]);
        i++;
      }
      if (i < lines.length) i++;
      blocks.push(
        <pre
          key={`b-${blockKey++}`}
          className="overflow-x-auto rounded-xl border border-zinc-800 bg-[#0b0b0f] p-3.5 font-mono text-xs leading-relaxed text-zinc-200"
        >
          <code>{codeLines.join("\n")}</code>
        </pre>
      );
      continue;
    }

    // Horizontal rule
    if (/^([-*_])\1{2,}$/.test(trimmed)) {
      blocks.push(
        <hr key={`b-${blockKey++}`} className="border-zinc-800/90 my-2" />
      );
      i++;
      continue;
    }

    // Heading
    const headingMatch = trimmed.match(/^(#{1,4})\s+(.+)$/);
    if (headingMatch) {
      const level = headingMatch[1].length;
      const content = renderInline(
        headingMatch[2],
        onOpenExternalUrl,
        `h-${blockKey}`
      );
      const cls =
        level === 1
          ? "text-base font-bold text-white pt-2"
          : level === 2
            ? "text-sm font-bold text-zinc-100 pt-2"
            : "text-sm font-semibold text-zinc-200 pt-1";
      blocks.push(
        <div key={`b-${blockKey++}`} className={cls}>
          {content}
        </div>
      );
      i++;
      continue;
    }

    // Blockquote
    if (trimmed.startsWith(">")) {
      const quoteLines: string[] = [];
      while (i < lines.length && lines[i].trim().startsWith(">")) {
        quoteLines.push(lines[i].trim().replace(/^>\s?/, ""));
        i++;
      }
      blocks.push(
        <blockquote
          key={`b-${blockKey++}`}
          className="border-l-2 border-cyan-500/50 bg-zinc-900/50 pl-3.5 pr-3 py-2 rounded-r-lg text-sm text-zinc-300 space-y-1"
        >
          {quoteLines.map((ql, idx) => (
            <div key={idx}>
              {renderInline(ql, onOpenExternalUrl, `q-${blockKey}-${idx}`)}
            </div>
          ))}
        </blockquote>
      );
      continue;
    }

    // Unordered list
    if (/^[-*+•]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*+•]\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^[-*+•]\s+/, ""));
        i++;
      }
      const listKey = blockKey++;
      blocks.push(
        <ul
          key={`b-${listKey}`}
          className="list-disc pl-5 space-y-1.5 text-sm text-zinc-300 marker:text-cyan-400/80"
        >
          {items.map((item, idx) => (
            <li key={idx} className="leading-relaxed">
              {renderInline(item, onOpenExternalUrl, `ul-${listKey}-${idx}`)}
            </li>
          ))}
        </ul>
      );
      continue;
    }

    // Ordered list
    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^\d+\.\s+/, ""));
        i++;
      }
      const listKey = blockKey++;
      blocks.push(
        <ol
          key={`b-${listKey}`}
          className="list-decimal pl-5 space-y-1.5 text-sm text-zinc-300 marker:text-cyan-400/80"
        >
          {items.map((item, idx) => (
            <li key={idx} className="leading-relaxed">
              {renderInline(item, onOpenExternalUrl, `ol-${listKey}-${idx}`)}
            </li>
          ))}
        </ol>
      );
      continue;
    }

    // Paragraph (preserve explicit line breaks)
    const paraLines: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() !== "" &&
      !lines[i].trim().startsWith("```") &&
      !lines[i].trim().startsWith(">") &&
      !/^(#{1,4})\s+/.test(lines[i].trim()) &&
      !/^[-*+•]\s+/.test(lines[i].trim()) &&
      !/^\d+\.\s+/.test(lines[i].trim()) &&
      !/^([-*_])\1{2,}$/.test(lines[i].trim())
    ) {
      paraLines.push(lines[i]);
      i++;
    }
    const paraKey = blockKey++;
    blocks.push(
      <p
        key={`b-${paraKey}`}
        className="text-sm leading-relaxed text-zinc-300 whitespace-pre-wrap break-words"
      >
        {paraLines.map((pl, idx) => (
          <Fragment key={idx}>
            {idx > 0 && <br />}
            {renderInline(pl, onOpenExternalUrl, `p-${paraKey}-${idx}`)}
          </Fragment>
        ))}
      </p>
    );
  }

  return blocks;
}

export function ReleaseNotesModal({
  lang,
  target,
  onClose,
  onOpenExternalUrl,
}: ReleaseNotesModalProps) {
  const t = STRINGS[lang];
  const notes = target.releaseNotes?.trim() ?? "";
  const safeReleaseUrl =
    target.releaseUrl && isSafeHttpUrl(target.releaseUrl)
      ? target.releaseUrl
      : null;

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-6 backdrop-blur-sm"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={`${target.modName} ${target.tagName}`}
        className="flex max-h-[85vh] w-full max-w-2xl flex-col overflow-hidden rounded-3xl border border-zinc-800 bg-[#121217] shadow-2xl"
      >
        {/* Cabecera */}
        <div className="shrink-0 flex items-start justify-between gap-4 border-b border-zinc-800/80 px-6 py-5">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2.5">
              <h2 className="text-xl font-bold tracking-tight text-white truncate">
                {target.modName}
              </h2>
              <span className="rounded-md border border-cyan-500/35 bg-cyan-500/10 px-2.5 py-0.5 font-mono text-xs font-semibold text-cyan-300">
                {target.tagName}
              </span>
              {target.isOutdated && (
                <span className="rounded-md border border-emerald-500/35 bg-emerald-500/10 px-2 py-0.5 text-[11px] font-semibold text-emerald-300">
                  {t.updateAvailableBadge}
                </span>
              )}
            </div>
            <p className="mt-1 text-xs font-medium uppercase tracking-wider text-zinc-400">
              {t.releaseNotesTitle}
            </p>
          </div>
          <button
            type="button"
            aria-label={t.close}
            onClick={onClose}
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-lg text-zinc-400 hover:bg-zinc-800 hover:text-white transition"
          >
            ×
          </button>
        </div>

        {/* Contenido scrolleable */}
        <div className="flex-1 overflow-y-auto px-6 py-5 space-y-3">
          {notes ? (
            renderMarkdown(notes, onOpenExternalUrl)
          ) : (
            <div className="rounded-2xl border border-zinc-800/80 bg-[#0d0d12] px-5 py-6 text-center text-sm text-zinc-400">
              {t.releaseNotesEmpty}
            </div>
          )}
        </div>

        {/* Pie */}
        <div className="shrink-0 flex flex-wrap items-center justify-between gap-3 border-t border-zinc-800/80 bg-[#0e0e13] px-6 py-4">
          <div>
            {safeReleaseUrl && (
              <button
                type="button"
                onClick={() => onOpenExternalUrl(safeReleaseUrl)}
                className="rounded-xl border border-sky-500/35 bg-sky-500/10 px-4 py-2 text-sm font-semibold text-sky-300 hover:border-sky-400/60 hover:bg-sky-500/20 hover:text-sky-200 transition"
              >
                {t.openReleaseOnGithub}
              </button>
            )}
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-xl border border-zinc-700 bg-[#141418] px-4 py-2 text-sm font-semibold text-zinc-200 hover:border-zinc-500 hover:text-white transition"
          >
            {t.close}
          </button>
        </div>
      </div>
    </div>
  );
}
