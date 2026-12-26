import { useMemo, useState, type FormEvent } from "react";
import { STRINGS, type Lang } from "../i18n";
import type { ComponentSource, CustomModInput } from "../types/catalog";

interface AddCustomModModalProps {
  lang: Lang;
  existingComponents: ComponentSource[];
  onClose: () => void;
  onSubmit: (input: CustomModInput) => Promise<void>;
}

type TargetTemplate = "custom_root" | "custom_dlssg" | "custom_ffx" | "plugins";

function normalizeGithubRepoClient(raw: string): string | null {
  let s = raw.trim();
  if (!s) return null;
  s = s.replace(/^https?:\/\//i, "");
  s = s.replace(/^www\./i, "");
  s = s.replace(/^github\.com\//i, "");
  s = s.split("?")[0].split("#")[0];
  s = s.replace(/^\/+|\/+$/g, "");
  s = s.replace(/\.git$/i, "");
  const parts = s.split("/");
  if (parts.length !== 2) return null;
  const [owner, repo] = parts.map((p) => p.trim());
  const valid = /^[A-Za-z0-9._-]+$/;
  if (!owner || !repo || !valid.test(owner) || !valid.test(repo)) return null;
  return `${owner}/${repo}`;
}

function slugifyId(name: string): string {
  return name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

function sanitizeFolderName(name: string): string {
  return name.trim().replace(/[<>:"/\\|?*]/g, "_");
}

function resolveTargetSubdir(template: TargetTemplate, folderName: string): string {
  switch (template) {
    case "custom_root":
      return `OptiScaler/custom/${folderName}/`;
    case "custom_dlssg":
      return `OptiScaler/custom/${folderName}/dlssg/`;
    case "custom_ffx":
      return `OptiScaler/custom/${folderName}/FFX/`;
    case "plugins":
      return "OptiScaler/plugins/";
  }
}

export function AddCustomModModal({
  lang,
  existingComponents,
  onClose,
  onSubmit,
}: AddCustomModModalProps) {
  const t = STRINGS[lang];
  const [name, setName] = useState("");
  const [repoInput, setRepoInput] = useState("");
  const [targetTemplate, setTargetTemplate] =
    useState<TargetTemplate>("custom_root");
  const [assetPattern, setAssetPattern] = useState("");
  const [description, setDescription] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const previewFolder =
    sanitizeFolderName(name) || (lang === "en" ? "<name>" : "<nombre>");
  const normalizedRepo = useMemo(
    () => normalizeGithubRepoClient(repoInput),
    [repoInput]
  );

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);

    const trimmedName = name.trim();
    if (!trimmedName) {
      setError(t.customModErrNameRequired);
      return;
    }

    const id = slugifyId(trimmedName);
    if (!id) {
      setError(t.customModErrNameInvalid);
      return;
    }

    const duplicate = existingComponents.some(
      (c) =>
        c.id.toLowerCase() === id ||
        c.name.trim().toLowerCase() === trimmedName.toLowerCase()
    );
    if (duplicate) {
      setError(t.customModErrDuplicate(trimmedName));
      return;
    }

    if (!repoInput.trim()) {
      setError(t.customModErrRepoRequired);
      return;
    }

    if (!normalizedRepo) {
      setError(t.customModErrRepoInvalid);
      return;
    }

    const safeFolder = sanitizeFolderName(trimmedName) || id;
    const installSubdir = resolveTargetSubdir(targetTemplate, safeFolder);

    setSaving(true);
    try {
      await onSubmit({
        name: trimmedName,
        repo: normalizedRepo,
        install_subdir: installSubdir,
        asset_pattern: assetPattern.trim() || null,
        description: description.trim() || null,
      });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-6 backdrop-blur-sm"
      onClick={(e) => {
        if (e.target === e.currentTarget && !saving) onClose();
      }}
    >
      <div className="w-full max-w-lg overflow-hidden rounded-3xl border border-zinc-800 bg-[#121217] shadow-2xl">
        {/* Cabecera */}
        <div className="flex items-start justify-between gap-4 border-b border-zinc-800/80 px-6 py-5">
          <div>
            <h2 className="text-xl font-bold tracking-tight text-white">
              {t.customModModalTitle}
            </h2>
            <p className="mt-0.5 text-sm text-zinc-400">
              {t.customModModalSubtitle}
            </p>
          </div>
          <button
            type="button"
            disabled={saving}
            onClick={onClose}
            className="flex h-8 w-8 items-center justify-center rounded-full text-lg text-zinc-400 hover:bg-zinc-800 hover:text-white transition disabled:opacity-40"
          >
            ×
          </button>
        </div>

        {/* Formulario */}
        <form onSubmit={(e) => void handleSubmit(e)}>
          <div className="space-y-4 px-6 py-5">
            {error && (
              <div className="rounded-xl border border-red-500/40 bg-red-500/10 px-4 py-3 text-xs font-medium text-red-300">
                {error}
              </div>
            )}

            <label className="block space-y-1.5">
              <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                {t.customModNameLabel} *
              </span>
              <input
                type="text"
                autoFocus
                value={name}
                disabled={saving}
                onChange={(e) => {
                  setName(e.target.value);
                  if (error) setError(null);
                }}
                placeholder={t.customModNamePlaceholder}
                className="h-10 w-full rounded-xl border border-zinc-700/80 bg-[#0c0c0f] px-3.5 text-sm text-zinc-100 placeholder:text-zinc-500 outline-none focus:border-cyan-500/60"
              />
            </label>

            <label className="block space-y-1.5">
              <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                {t.customModRepoLabel} *
              </span>
              <input
                type="text"
                value={repoInput}
                disabled={saving}
                onChange={(e) => {
                  setRepoInput(e.target.value);
                  if (error) setError(null);
                }}
                placeholder={t.customModRepoPlaceholder}
                className="h-10 w-full rounded-xl border border-zinc-700/80 bg-[#0c0c0f] px-3.5 font-mono text-xs text-zinc-100 placeholder:text-zinc-500 outline-none focus:border-cyan-500/60"
              />
              {normalizedRepo &&
                repoInput.trim().toLowerCase() !== normalizedRepo.toLowerCase() && (
                  <div className="text-[11px] font-mono text-cyan-300/90">
                    {t.customModRepoNormalized(normalizedRepo)}
                  </div>
                )}
            </label>

            <label className="block space-y-1.5">
              <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                {t.customModTargetLabel}
              </span>
              <select
                value={targetTemplate}
                disabled={saving}
                onChange={(e) =>
                  setTargetTemplate(e.target.value as TargetTemplate)
                }
                className="h-10 w-full rounded-xl border border-zinc-700/80 bg-[#0c0c0f] px-3.5 font-mono text-xs text-zinc-100 outline-none focus:border-cyan-500/60"
              >
                <option value="custom_root" className="bg-[#141418]">
                  {`OptiScaler/custom/${previewFolder}/`}
                </option>
                <option value="custom_dlssg" className="bg-[#141418]">
                  {`OptiScaler/custom/${previewFolder}/dlssg/`}
                </option>
                <option value="custom_ffx" className="bg-[#141418]">
                  {`OptiScaler/custom/${previewFolder}/FFX/`}
                </option>
                <option value="plugins" className="bg-[#141418]">
                  OptiScaler/plugins/
                </option>
              </select>
            </label>

            <label className="block space-y-1.5">
              <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                {t.customModFilterLabel}
              </span>
              <input
                type="text"
                value={assetPattern}
                disabled={saving}
                onChange={(e) => setAssetPattern(e.target.value)}
                placeholder={t.customModFilterPlaceholder}
                className="h-10 w-full rounded-xl border border-zinc-700/80 bg-[#0c0c0f] px-3.5 font-mono text-xs text-zinc-100 placeholder:text-zinc-500 outline-none focus:border-cyan-500/60"
              />
              <p className="text-[11px] text-zinc-500">{t.customModFilterHint}</p>
            </label>

            <label className="block space-y-1.5">
              <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                {t.customModDescLabel}
              </span>
              <input
                type="text"
                value={description}
                disabled={saving}
                onChange={(e) => setDescription(e.target.value)}
                placeholder={t.customModDescPlaceholder}
                className="h-10 w-full rounded-xl border border-zinc-700/80 bg-[#0c0c0f] px-3.5 text-sm text-zinc-100 placeholder:text-zinc-500 outline-none focus:border-cyan-500/60"
              />
            </label>
          </div>

          {/* Pie */}
          <div className="flex items-center justify-end gap-3 border-t border-zinc-800/80 bg-[#0e0e13] px-6 py-4">
            <button
              type="button"
              disabled={saving}
              onClick={onClose}
              className="rounded-xl border border-zinc-700 bg-[#141418] px-4 py-2 text-sm font-semibold text-zinc-300 hover:border-zinc-500 hover:text-white transition disabled:opacity-50"
            >
              {t.customModCancel}
            </button>
            <button
              type="submit"
              disabled={saving}
              className="rounded-xl bg-gradient-to-r from-sky-500 to-cyan-400 px-5 py-2 text-sm font-semibold text-zinc-950 shadow-sm shadow-cyan-500/20 hover:brightness-110 transition disabled:opacity-50"
            >
              {saving ? t.customModSaving : t.customModSubmit}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
