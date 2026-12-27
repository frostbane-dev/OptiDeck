import type { CatalogViewPayload, ComponentSource } from "../types/catalog";

const OFFICIAL_OPTISCALER_REPOS = new Set([
  "optiscaler/optiscaler-nightly",
  "optiscaler/optiscaler",
]);

const OFFICIAL_CHANNELS = new Set(["official-nightly", "official-stable"]);

/** Plugins de Frame Generation o ASI que pueden duplicar hooks con forks/compilaciones custom de OptiScaler. */
const HOOK_SENSITIVE_IDS = new Set([
  "optipatcher-mods",
  "mfg-unlocker",
  "noexcuse-fg",
  "dlssg-to-fsr3",
  "dlssg_to_xefg",
  "anr-fg",
  "deltafg31",
  "helixsr-hlx",
  "dlss-enabler-headless",
]);

export interface ModConflictWarning {
  customCoreLabel: string;
  conflictingMods: string[];
}

function isHookSensitivePlugin(comp: ComponentSource): boolean {
  const idLower = comp.id.toLowerCase();
  if (HOOK_SENSITIVE_IDS.has(idLower)) return true;
  if (comp.category === "frame_generation") return true;
  if (comp.user_custom) {
    const text = `${comp.id} ${comp.name}`.toLowerCase();
    return (
      text.includes("fg") ||
      text.includes("frame") ||
      text.includes("patcher") ||
      text.includes("unlocker") ||
      text.includes("dlssg")
    );
  }
  return false;
}

/**
 * Detecta si el usuario ha seleccionado un fork custom o Custom OptiScaler.dll
 * junto con plugins de Frame Generation / ASI susceptibles de duplicar hooks.
 * No bloquea la instalación: solo informa claramente antes de instalar.
 */
export function detectModConflicts(params: {
  hasCustomOptiDll: boolean;
  optiScalerChannel: string | null;
  selectedInstallIds: string[];
  catalogView: CatalogViewPayload | null;
}): ModConflictWarning | null {
  const { hasCustomOptiDll, optiScalerChannel, selectedInstallIds, catalogView } =
    params;

  const optiComp = catalogView?.catalog.components.find(
    (c) => c.id === "optiscaler"
  );
  const optiCache = catalogView?.cache.components.find(
    (c) => c.component_id === "optiscaler"
  );

  let customCoreLabel: string | null = null;

  if (hasCustomOptiDll) {
    customCoreLabel = "Custom OptiScaler.dll";
  } else if (
    optiScalerChannel &&
    !OFFICIAL_CHANNELS.has(optiScalerChannel.toLowerCase())
  ) {
    const ch = optiComp?.github?.channels?.find(
      (c) => c.id.toLowerCase() === optiScalerChannel.toLowerCase()
    );
    customCoreLabel = ch ? `${ch.label} (${ch.repo})` : optiScalerChannel;
  } else if (
    optiCache?.configured_repo &&
    !OFFICIAL_OPTISCALER_REPOS.has(optiCache.configured_repo.toLowerCase())
  ) {
    customCoreLabel = optiCache.configured_repo;
  }

  if (!customCoreLabel) return null;

  const allComponents = catalogView?.catalog.components ?? [];
  const selectedSet = new Set(selectedInstallIds.map((id) => id.toLowerCase()));

  const conflictingMods = allComponents
    .filter(
      (c) =>
        c.id !== "optiscaler" &&
        selectedSet.has(c.id.toLowerCase()) &&
        isHookSensitivePlugin(c)
    )
    .map((c) => c.name);

  if (conflictingMods.length === 0) return null;

  return {
    customCoreLabel,
    conflictingMods,
  };
}
