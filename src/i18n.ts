import type { LogLine } from "./types/catalog";

export type Lang = "es" | "en";

export const MOD_DESCRIPTIONS_EN: Record<string, string> = {
  optiscaler:
    "Core upscaling middleware (DLSS / XeSS / FSR 2 / FSR 3.1 / FSR 4) with modular OptiScaler/ folder layout.",
  "dlssg-to-fsr3":
    "Translates NVIDIA DLSS-G Frame Generation to AMD FSR 3 Frame Gen (Nukem9/dlssg-to-fsr3; also supports local import).",
  dlssg_to_xefg:
    "FakeMichau's official bridge for Intel XeSS Multi Frame Gen (requires libxess_fg.dll from intel/xess inside OptiScaler/).",
  "xess-sdk":
    "Official Intel XeSS upscaling (libxess.dll) and XeSS Frame Generation / XeLL libraries (libxess_fg.dll, libxell.dll).",
  "optipatcher-mods":
    "ASI plugin that unlocks native DLSS / Frame Gen inputs without GPU spoofing.",
  "mfg-unlocker":
    "ASI plugin (dashdogy/MFG-Unlocker) to unlock Multi Frame Generation; automatically renames MFGUnlocker.dll to OptiScaler/plugins/MFGUnlocker.asi.",
  "dlss-runtime-dlls":
    "Official Windows nvngx_dlss.dll / nvngx_dlssg.dll / nvngx_dlssd.dll runtime binaries installed into OptiScaler/streamline/.",
  "nvidia-streamline":
    "NVIDIA Streamline runtime DLLs (sl.*.dll, NvLowLatencyVk.dll) required inside OptiScaler/streamline/ for DLSSG Output (GitHub or local import).",
  "anr-fg":
    "Apex Compute neural Frame Generation addon (apex-compute/ANR) for OptiScaler/custom/.",
  dittosr:
    "Lightweight temporal upscaler derived from GSR 2 (Vancete/DittoSR) compatible with OptiScaler/custom/.",
  "noexcuse-fg":
    "Official OptiScaler Multi Frame Generation plugin (2x–6x) tailored for AMD GPUs and handhelds (versodv/NoExcuse-FG).",
  "helixsr-hlx":
    "Official lonewolf0622/HelixSR suite with HLX compute models (DLSS 3.7 HLX, FSR 4.1.x HLX / VK, and HelixSR-FG).",
  deltafg31:
    "Community mod without a stable public GitHub release. Import it from your local OptiScaler/custom/DeltaFG31 folder.",
  "dlss-enabler-headless":
    "dlss-enabler-headless.dll companion module (artur-graniszewski/DLSS-Enabler only ships an .exe setup on GitHub). Importable locally.",
};

export const PRESET_NAMES_EN: Record<string, string> = {
  minimal: "Minimal",
  standard: "Standard",
  "full-stack": "Full Stack",
};

export function getModDescription(
  lang: Lang,
  id: string,
  fallbackEs: string
): string {
  if (lang === "en") {
    return MOD_DESCRIPTIONS_EN[id] ?? fallbackEs;
  }
  return fallbackEs;
}

export function getPresetName(
  lang: Lang,
  id: string,
  fallbackEs: string
): string {
  if (lang === "en") {
    return PRESET_NAMES_EN[id] ?? fallbackEs;
  }
  return fallbackEs;
}

export const STRINGS = {
  es: {
    navGames: "Juegos / Instalar",
    navDownloads: "Descargas y Caché",
    navBenchmarks: "Benchmarks",
    navLogs: "Registro",
    cacheUpToDate: "Caché al día",
    cacheUpdates: "Actualizaciones",
    cacheUnknown: "Sin comprobar",
    cacheChecking: "Comprobando…",
    importLocal: "Importar carpeta local…",
    importLocalTip: "Importa tus mods locales (ej. desde OptiScaler/custom/ o streamline/) a la caché de OptiDeck.",
    importing: "Importando…",
    localCache: "Caché local",
    helpGuideTip: "Abrir guía rápida",

    welcomeTitle: "Bienvenido a OptiDeck",
    welcomeSubtitle: "Gestiona OptiScaler, Frame Gen y upscalers en 3 pasos sencillos.",
    welcomeStep1Title: "1. Descargas y Caché",
    welcomeStep1Body: "Descarga los mods una vez a tu caché local. Si eres nuevo, deja Official Nightly seleccionado, pulsa \"Solo recomendados\" y luego \"Descargar seleccionados\".",
    welcomeStep2Title: "2. Juegos / Instalar",
    welcomeStep2Body: "Añade la carpeta de tu juego (o arrástrala), confirma la Proxy DLL recomendada y pulsa \"Instalar (1 clic)\". Dentro del juego, pulsa Insert para abrir el menú de OptiScaler.",
    welcomeStep3Title: "3. Compilaciones custom y consejos",
    welcomeStep3Body: "Usa el selector de Canal o \"OptiScaler.dll Custom\" si tienes una compilación modificada con hooks extra (ej. FSR 4.1.1 HLX, DLSS 3.7 HLX). Añade un GitHub Token (opcional) si llegas al límite de descargas, y usa \"Desinstalar y restaurar (1 clic)\" para dejar el juego limpio. Consejo: si un juego se cierra al abrir, cierra temporalmente RTSS / MSI Afterburner (u otros overlays).",
    welcomeDontShow: "No volver a mostrar al iniciar",
    welcomeDone: "Entendido, empezar",

    updatesBannerTitle: (n: number) =>
      n === 1
        ? "Hay 1 actualización disponible en la caché"
        : `Hay ${n} actualizaciones disponibles en la caché`,
    updatesBannerAction: "Ir a Descargas →",

    appUpdateAvailable: (ver: string) =>
      `Nueva versión de OptiDeck disponible: v${ver}`,
    appUpdateNowBtn: "Actualizar ahora",
    appUpdateDownloading: (pct: number | null) =>
      pct !== null ? `Descargando… ${pct}%` : "Descargando…",
    appUpdateInstalling: "Instalando y reiniciando…",
    appUpdateDismissTip: "Descartar aviso",
    appUpdateError: (err: string) => `Error al actualizar: ${err}`,

    rateLimitBanner: (mins: number) =>
      `Límite de consultas de GitHub alcanzado (60/h). Espera ~${mins} min (aprox. 1 hora máx.) o añade un GitHub Token en Ajustes.`,
    githubTokenBtn: "GitHub Token",
    githubTokenTip: "Opcional: añade un Personal Access Token de GitHub para subir el límite de consultas de 60/h a 5,000/h.",
    githubTokenActive: "Token activo (5,000/h)",
    githubTokenPlaceholder: "ghp_... o github_pat_... (opcional, sube límite a 5,000 req/h)",
    githubTokenSave: "Guardar token",
    githubTokenClear: "Quitar",
    customOptiBtn: "OptiScaler.dll custom…",
    customOptiTip: "Selecciona un archivo OptiScaler.dll modificado o de un fork para usarlo en lugar de la Nightly oficial.",
    customOptiActive: "OptiScaler.dll: Custom activo",
    customOptiRevertBtn: "× Oficial",
    customOptiResetTip: "Volver a usar la Nightly oficial de GitHub",
    customOptiBadge: "OptiScaler.dll Custom",
    optiChannelLabel: "Canal:",
    optiChannelTip: "Elige el canal/fuente de OptiScaler definido en sources.json (por defecto Official Nightly) o activa un OptiScaler.dll Custom Local, que siempre tiene prioridad.",
    optiChannelCustomOption: "Custom Local (OptiScaler.dll)",
    pickDllTitle: "Selecciona tu archivo OptiScaler.dll custom",
    pickExeTitle: "Selecciona el ejecutable (.exe) principal del juego",
    pickGameFolderTitle: "Selecciona la carpeta del juego",

    gamesTitle: "Juegos / Instalar",
    gamesSubtitle:
      "Selecciona o arrastra la carpeta de un juego para detectar su ejecutable e instalar OptiScaler en 1 clic.",
    dropScanning: "Analizando carpeta del juego…",
    dropPrompt: "Arrastra la carpeta del juego aquí",
    dropSub: "o haz clic para explorar en tu equipo",
    recentGames: "Juegos recientes",
    changeCover: "Carátula",
    launchGame: "Lanzar",
    openGame: "Abrir",
    removeRecent: "Quitar de recientes",

    backToGames: "← Volver a la biblioteca",
    addGameBtn: "+ AGREGAR JUEGO",
    scanLibrariesBtn: "Escanear bibliotecas",
    scanLibrariesTip: "Detecta automáticamente juegos instalados en Steam, Epic Games, Heroic y Lutris.",
    scanModalTitle: "Escanear bibliotecas de juegos",
    scanModalSubtitle: "Detecta juegos instalados en Steam, Epic Games, Heroic y Lutris e impórtalos con su carátula.",
    scanModalScanning: "Buscando juegos instalados en tus bibliotecas…",
    scanModalEmpty: "No se encontraron juegos instalados en las bibliotecas soportadas (Steam, Epic, Heroic, Lutris).",
    scanModalSearchPlaceholder: "Filtrar juegos encontrados…",
    scanModalSelectAllNew: "Seleccionar nuevos",
    scanModalDeselectAll: "Deseleccionar",
    scanModalAlreadyAdded: "Ya agregado",
    scanModalCoverFound: "Carátula Steam",
    scanModalImportBtn: (n: number) => `Importar seleccionados (${n})`,
    scanModalImporting: "Importando…",
    scanModalRescan: "Re-escanear",
    scanModalFoundCount: (total: number, added: number) =>
      `${total} encontrado${total === 1 ? "" : "s"} · ${added} ya en biblioteca`,

    viewLogBtn: "View Log",
    viewLogTip: "Abrir visor rápido de OptiScaler.log",
    logModalTitle: "OptiScaler.log",
    logModalAutoRefresh: "Auto-refresh (2s)",
    logModalRefresh: "Actualizar",
    logModalCopy: "Copiar log",
    logModalCopied: "¡Copiado!",
    logModalSearchPlaceholder: "Filtrar líneas…",
    logModalEmptyFile: "El archivo OptiScaler.log existe pero está vacío.",
    logModalNotFoundTitle: "OptiScaler.log todavía no existe",
    logModalNotFoundBody:
      "Inicia el juego al menos una vez con OptiScaler instalado para que se genere el archivo de registro en esta carpeta.",
    logModalNoMatches: "Ninguna línea coincide con el filtro actual.",
    logModalTruncated: "Mostrando los últimos 2 MB del archivo.",
    logModalLinesCount: (shown: number, total: number) =>
      shown === total ? `${total} líneas` : `${shown} de ${total} líneas`,

    cardBadgeActive: "Active",
    cardBadgeDetected: "Detectado",
    cardBadgeReady: "Ready",
    cardNoProxy: "Sin proxy",
    cardDefaultPreset: "Sin instalar",
    cardLastOpened: (date: string) => `Último: ${date}`,
    updateAllGamesBtn: "Actualizar en todos los juegos",
    updateAllGamesTip:
      "Propaga las versiones más recientes de la caché local a todos los juegos registrados con OptiDeck instalado, conservando su Proxy DLL y OptiScaler.ini.",
    updatingAllGames: "Actualizando juegos…",
    updateAllSummary: (u: number, s: number, f: number) =>
      `Actualización completada: ${u} actualizado${u === 1 ? "" : "s"}, ${s} omitido${s === 1 ? "" : "s"} (sin instalar)${f > 0 ? `, ${f} con error` : ""}.`,
    searchGamesPlaceholder: "Buscar juegos en tu biblioteca…",
    gamesCount: (n: number) => (n === 1 ? "1 juego" : `${n} juegos`),
    configureGameTip: "Configurar OptiScaler",
    noSearchMatches: "Ningún juego coincide con tu búsqueda.",
    changeExe: "Cambiar .exe...",
    changeExeTip: "Elige manualmente otro ejecutable (.exe) dentro de la carpeta del juego para lanzarlo.",
    customExeBadge: ".exe manual",
    dllInstallFolderLabel: "Carpeta de DLLs:",
    changeGame: "Cambiar juego",
    statusClean: "Limpio",
    statusInstalled: (ver: string) => `OptiScaler ${ver} instalado`,
    statusPrev: "Instalación previa",
    reshadeDetected: "ReShade detectado",
    antiCheatBadge: "Anti-Cheat",
    antiCheatWarningTitle: (list: string) => `Anti-Cheat detectado: ${list}`,
    antiCheatWarningBody:
      "Inyectar DLLs proxy o OptiScaler en juegos protegidos con Anti-Cheat puede impedir el inicio o provocar bloqueos en modos online. Úsalo solo en modo offline o un jugador.",
    proxyDll: "Proxy DLL",
    recommended: "recomendado",
    inUse: "en uso",
    quickPreset: "Preset rápido",
    wineCopyLabel: "Proton / Steam (Linux)",
    copyWineOverridesBtn: "WINEDLLOVERRIDES",
    copyWineOverridesTip: (cmd: string) =>
      `Copiar comando para Steam / Heroic en Linux: ${cmd}`,
    copy: "Copiar",
    copied: "¡Copiado!",
    linuxLaunchDisabledLabel: "Lanzar desde launcher",
    linuxLaunchDisabledTip:
      "En Linux, lanza el juego desde Steam, Heroic o Lutris para que Proton/Wine aplique las variables de entorno.",
    linuxLaunchBanner:
      "En Linux, lanza el juego directamente desde su launcher (Steam, Heroic o Lutris) usando los comandos o variables de entorno mostrados abajo.",
    launcherEnvGuideTitle: "Comandos y variables para Linux / Proton",
    launcherTabSteam: "Steam (Launch Options)",
    launcherTabHeroic: "Heroic Games Launcher (Env Vars)",
    launcherCopyAllEnv: "Copiar todas",
    heroicNvapiWarnTitle: "Heroic Games Launcher: falta soporte DXVK-NVAPI / DLSS",
    heroicNvapiWarnBoth:
      "Comprobación en solo lectura: falta activar 'autoInstallDxvkNvapi' en los ajustes de Heroic y no se encontró nvapi64.dll en el prefijo Wine. Activa DXVK-NVAPI en los ajustes del juego dentro de Heroic para que DLSS/NVAPI funcione.",
    heroicNvapiWarnConfig:
      "Comprobación en solo lectura: 'autoInstallDxvkNvapi' no está activado en los ajustes de Heroic para este juego. Actívalo en Heroic para asegurar soporte completo de DLSS/NVAPI.",
    heroicNvapiWarnDll:
      "Comprobación en solo lectura: no se encontró nvapi64.dll en drive_c/windows/system32 del prefijo Wine. Activa 'Auto Install/Update DXVK-NVAPI' en Heroic y abre el juego una vez para instalarlo.",
    proxyHotSwapBadge: "Hot-swap activo",
    proxyHotSwapBtn: "Hot-swap .dll…",
    proxyHotSwapTip:
      "Reemplaza el binario del Proxy DLL directamente en la carpeta del juego sin desinstalar ni tocar el backup original.",
    dllHotSwapBtn: "Hot-swap .dll…",
    dllHotSwapTip:
      "Reemplaza esta DLL directamente en la carpeta del juego sin desinstalar ni sobrescribir el backup limpio.",
    dllHotSwappedNotice: (name: string) =>
      `✓ Hot-swap completado: ${name} (sin reinstalar)`,

    iniTitle: "Editor rápido de OptiScaler.ini",
    iniScopeGame: "Este juego (OptiScaler.ini)",
    iniScopeGlobal: "Perfil Global / Default",
    iniGlobalHint:
      "Este perfil global se aplicará automáticamente a cada nueva instalación de OptiScaler.",
    iniGameMissingHint:
      "Aún no existe OptiScaler.ini en este juego. Puedes editar y guardar el Perfil Global o crear el archivo al guardar.",
    iniApplyGlobalBtn: "Aplicar global a este juego",
    iniSaveGlobal: "Guardar perfil global",
    iniPresetsLabel: "Presets INI:",
    iniPresetQuality: "Calidad",
    iniPresetPerfFg: "Rendimiento FG",
    iniPresetDebug: "Debug / Benchmark",
    iniPresetMfgUnlocker: "MFG Unlocker",
    iniPresetUpscalerDlss: "Upscaler DLSS",
    iniPresetStreamlineDlss: "Streamline DLSS",
    iniOverlay: "Overlay Menu",
    iniShowFps: "Mostrar FPS (ShowFps)",
    iniDxgiSpoof: "DXGI Spoof",
    iniStreamlineSpoof: "Streamline Spoofing",
    iniLoadAsiPlugins: "Cargar plugins ASI",
    iniDx12Upscaler: "DX12 Upscaler",
    iniFgType: "Frame Gen (FGType)",
    iniHdr: "HDR",
    iniSharpnessToggle: "Nitidez (Sharpness)",
    iniMenuKey: "Tecla de menú",
    iniFpsCap: "Límite FPS (0 = libre)",
    iniSave: "Guardar INI",
    iniSaved: "Guardado",
    iniSavedPresetsLabel: "Mis presets guardados:",
    iniSavedPresetsEmpty: "Sin presets propios todavía.",
    iniSavePresetPlaceholder: "Nombre del preset (ej. Cyberpunk FG)…",
    iniSavePresetBtn: "+ Guardar preset",
    iniApplyPresetTip: "Aplicar y guardar este preset en 1 clic",
    iniRenamePresetTip: "Renombrar preset",
    iniDeletePresetTip: "Eliminar preset",
    iniRenameConfirm: "OK",
    iniRenameCancel: "Cancelar",

    dllSelectorTitle: "Selector de versiones de DLLs y Hot-Swap (Pruebas A/B)",
    dllSelectorSubtitle:
      "Almacena varias versiones locales o haz hot-swap directo de una .dll en el juego instalado sin desinstalar ni tocar el backup limpio.",
    dllDefaultGlobal: "Por defecto (caché global)",
    dllAddVersionBtn: "+ Añadir .dll",
    dllLabelPrompt: "Etiqueta de versión (ej. 3.7.20):",
    dllPickTitle: (dllName: string) => `Selecciona un archivo ${dllName}`,
    dllDeleteTip: "Eliminar esta versión de la bóveda local",
    dllAppliedBadge: "A/B activo",
    dllInjectedNotice: (name: string) => `✓ ${name} aplicada para este juego`,

    conflictWarningTitle: "Posible conflicto de hooks detectado (aviso no bloqueante)",
    conflictWarningBody: (core: string, mods: string) =>
      `Estás combinando ${core} con plugins de Frame Generation / hooks (${mods}). Algunas compilaciones custom o forks ya incluyen parches propios y pueden duplicar hooks (crasheos o pantalla negra). Puedes continuar igualmente o desmarcar los plugins redundantes.`,

    benchTitle: "Comparador de Benchmarks (CSV / JSON)",
    benchSubtitle:
      "Importa capturas de MangoHud, CapFrameX o MSI Afterburner para comparar FPS promedio, 1% lows, 0.1% lows y frametime lado a lado.",
    benchImportBtn: "+ Importar CSV / JSON",
    benchClearAll: "Limpiar todo",
    benchEmptyTitle: "Importa 2 o más capturas para compararlas lado a lado",
    benchEmptySub:
      "Compatible con CSV de MangoHud / MSI Afterburner y JSON de CapFrameX (o CSV/JSON genéricos con FPS/frametime).",
    benchAvgFps: "FPS Promedio",
    benchLow1: "1% Lows",
    benchLow01: "0.1% Lows",
    benchFrametime: "Frametime prom.",
    benchSamples: (n: number) => `${n.toLocaleString()} muestras`,
    benchBaseline: "Base",
    benchSetBaseline: "Usar como base",
    benchRenameTip: "Renombrar captura",
    benchRemoveTip: "Quitar captura",
    benchMetricCol: "Métrica",
    benchBestBadge: "Mejor",
    benchImportError: (file: string, err: string) => `Error en ${file}: ${err}`,

    modsReady: (n: number) => `Mods disponibles en caché (${n})`,
    missingFromPreset: (n: number) =>
      `${n} del preset sin descargar → Ir a Descargas`,
    noCachedMods: "Aún no tienes mods descargados en la caché local.",
    goToDownloads: "Ir a Descargas y Caché",
    managedFiles: (n: number) => `${n} archivos gestionados en`,
    modsToCopy: (n: number) => (n === 1 ? "mod listo" : "mods listos"),
    toCopy: "a copiar",
    installBtn: "Instalar (1 clic)",
    installing: "Instalando…",
    uninstallBtn: "Desinstalar y restaurar (1 clic)",
    uninstalling: "Restaurando…",

    dlTitle: "Descargas y Caché",
    dlSubtitle:
      "Elige qué mods descargar a la caché local antes de instalarlos en tus juegos.",
    selectAll: "Seleccionar todos",
    uncheckAll: "Deseleccionar todo",
    onlyRecommended: "Solo recomendados",
    downloadSelected: (n: number) => `Descargar seleccionados (${n})`,
    downloadSelectedEmptyTip:
      "Selecciona uno o más mods para descargar o actualizar.",
    downloading: "Descargando…",
    cacheFolder: "Carpeta de caché:",
    cleanCacheBtn: "Limpiar caché",
    cleanCacheTip:
      "Elimina archivos temporales (.part, .tmp, staging) y versiones antiguas que ya no correspondan a la caché actual.",
    cleaningCache: "Limpiando…",
    cacheCleanedResult: (mb: string, files: number) =>
      `✓ ${mb} liberados (${files} arch.)`,
    cacheAlreadyClean: "✓ Caché ya limpia",
    changeFolder: "Cambiar carpeta…",
    changeFolderTip: "Elige en qué disco o carpeta guardar los paquetes descargados de la caché.",
    cacheTag: "Caché:",
    notDownloaded: "No descargado",
    latestTag: "Última:",
    whatsNewBtn: "Novedades",
    whatsNewTip: "Ver las notas de versión (changelog) de esta compilación",
    releaseNotesTitle: "Notas de versión",
    releaseNotesEmpty: "No se proporcionaron notas de versión para esta compilación.",
    openReleaseOnGithub: "Abrir release en GitHub ↗",
    updateAvailableBadge: "Actualización disponible",
    close: "Cerrar",
    download: "Descargar",
    update: "Actualizar",
    verify: "Verificar",
    verifyTip: "Comprueba si hay una versión más reciente en GitHub y verifica la integridad SHA-256 en caché.",
    reimport: "Reimportar",
    importLocalBtn: "Importar local",
    deleteCacheTip: "Eliminar de la caché para liberar espacio",
    includeSetupBat: "Incluir instalador",
    exportedOpen: "Exportado · Abrir carpeta →",
    exportPortable: (n: number) => `Exportar pack portable (${n})…`,
    exporting: "Exportando…",

    addCustomModBtn: "+ Añadir mod custom",
    addCustomModTip: "Añade un mod personalizado desde un repositorio de GitHub a tu lista local.",
    exportCustomModsBtn: "Exportar JSON",
    exportCustomModsTip: "Exporta tu lista de mods personalizados a un archivo custom_mods.json.",
    importCustomModsBtn: "Importar JSON",
    importCustomModsTip: "Importa un archivo custom_mods.json fusionándolo sin sobrescribir sources.json ni duplicar mods.",
    customModsExportedNotice: (n: number) => `✓ ${n} mod${n === 1 ? "" : "s"} exportado${n === 1 ? "" : "s"}`,
    customModsImportedNotice: (imp: number, dup: number, inv: number) =>
      `✓ ${imp} importado${imp === 1 ? "" : "s"}${dup > 0 ? ` · ${dup} duplicado${dup === 1 ? "" : "s"}` : ""}${inv > 0 ? ` · ${inv} inválido${inv === 1 ? "" : "s"}` : ""}`,
    removeCustomModTip: "Eliminar mod personalizado de tu lista",
    userCustomBadge: "Usuario",
    customModModalTitle: "Añadir mod personalizado",
    customModModalSubtitle:
      "Conecta cualquier repositorio de GitHub con releases para descargarlo e instalarlo con OptiDeck.",
    customModNameLabel: "Nombre para mostrar",
    customModNamePlaceholder: "ej. MiNuevoFG",
    customModRepoLabel: "Repositorio de GitHub",
    customModRepoPlaceholder: "owner/repo o https://github.com/owner/repo",
    customModRepoNormalized: (repo: string) => `Se guardará como: ${repo}`,
    customModTargetLabel: "Carpeta de destino en el juego (OptiScaler v10)",
    customModFilterLabel: "Filtro de archivo (opcional)",
    customModFilterPlaceholder: "ej. .zip, .dll (vacío = auto .zip/.7z/.dll)",
    customModFilterHint:
      "Déjalo vacío para detectar automáticamente el primer .zip, .7z o .dll de la release.",
    customModDescLabel: "Descripción corta (opcional)",
    customModDescPlaceholder: "Breve nota sobre qué hace este mod…",
    customModCancel: "Cancelar",
    customModSubmit: "Añadir mod",
    customModSaving: "Guardando…",
    customModErrNameRequired: "Introduce un nombre para mostrar.",
    customModErrNameInvalid: "El nombre debe incluir al menos una letra o número.",
    customModErrRepoRequired: "Introduce un repositorio de GitHub (owner/repo o URL).",
    customModErrRepoInvalid:
      "Formato inválido. Usa 'owner/repo' o 'https://github.com/owner/repo'.",
    customModErrDuplicate: (name: string) =>
      `Ya existe un mod con el nombre o ID '${name}'.`,

    logTitle: "Registro de actividad",
    logSubtitle:
      "Historial completo de descargas, backups, instalaciones y errores en tiempo real.",
    copyAll: "Copiar todo",
    clear: "Limpiar",
    noLogs: "Sin eventos registrados todavía.",
  },
  en: {
    navGames: "Games / Install",
    navDownloads: "Downloads & Cache",
    navBenchmarks: "Benchmarks",
    navLogs: "Activity Log",
    cacheUpToDate: "Cache up to date",
    cacheUpdates: "Updates available",
    cacheUnknown: "Not checked",
    cacheChecking: "Checking…",
    importLocal: "Import local folder…",
    importLocalTip: "Import local mods (e.g. from OptiScaler/custom/ or streamline/) into OptiDeck's cache.",
    importing: "Importing…",
    localCache: "Local cache",
    helpGuideTip: "Open quick guide",

    welcomeTitle: "Welcome to OptiDeck",
    welcomeSubtitle: "Manage OptiScaler, Frame Gen, and upscalers in 3 simple steps.",
    welcomeStep1Title: "1. Downloads & Cache",
    welcomeStep1Body: "Download mods once into your local cache. If you're new, leave Official Nightly selected, click \"Recommended only\", then \"Download selected\".",
    welcomeStep2Title: "2. Games / Install",
    welcomeStep2Body: "Add your game folder (or drag & drop it), confirm the recommended Proxy DLL, and click \"Install (1 click)\". In-game, press Insert to open the OptiScaler menu.",
    welcomeStep3Title: "3. Custom builds & tips",
    welcomeStep3Body: "Use the Channel selector or \"Custom OptiScaler.dll\" if you have a forked build with extra hooks (e.g. FSR 4.1.1 HLX, DLSS 3.7 HLX). Add a GitHub Token (optional) to avoid rate limits, and use \"Uninstall & restore (1 click)\" to leave any game spotless. Tip: if a game crashes on launch, temporarily close RTSS / MSI Afterburner (or other overlays).",
    welcomeDontShow: "Don't show again on startup",
    welcomeDone: "Got it, let's go",

    updatesBannerTitle: (n: number) =>
      n === 1
        ? "1 mod update is available in cache"
        : `${n} mod updates are available in cache`,
    updatesBannerAction: "Go to Downloads →",

    appUpdateAvailable: (ver: string) =>
      `New OptiDeck version available: v${ver}`,
    appUpdateNowBtn: "Update now",
    appUpdateDownloading: (pct: number | null) =>
      pct !== null ? `Downloading… ${pct}%` : "Downloading…",
    appUpdateInstalling: "Installing & restarting…",
    appUpdateDismissTip: "Dismiss notice",
    appUpdateError: (err: string) => `Update failed: ${err}`,

    rateLimitBanner: (mins: number) =>
      `GitHub API rate limit reached (60/hr). Wait ~${mins} min (up to ~1 hour) or add a GitHub Token in Settings.`,
    githubTokenBtn: "GitHub Token",
    githubTokenTip: "Optional: add a GitHub Personal Access Token to raise the API limit from 60/hr to 5,000/hr.",
    githubTokenActive: "Token active (5,000/hr)",
    githubTokenPlaceholder: "ghp_... or github_pat_... (optional, raises limit to 5,000 req/hr)",
    githubTokenSave: "Save token",
    githubTokenClear: "Remove",
    customOptiBtn: "Custom OptiScaler.dll…",
    customOptiTip: "Select a custom/fork OptiScaler.dll build to use instead of the official Nightly.",
    customOptiActive: "OptiScaler.dll: Custom active",
    customOptiRevertBtn: "× Official",
    customOptiResetTip: "Revert to official GitHub Nightly",
    customOptiBadge: "Custom OptiScaler.dll",
    optiChannelLabel: "Channel:",
    optiChannelTip: "Choose the OptiScaler channel/source defined in sources.json (default: Official Nightly) or activate a local Custom OptiScaler.dll, which always takes priority.",
    optiChannelCustomOption: "Custom Local (OptiScaler.dll)",
    pickDllTitle: "Select your custom OptiScaler.dll file",
    pickExeTitle: "Select the game's main executable (.exe)",
    pickGameFolderTitle: "Select game folder",

    gamesTitle: "Games / Install",
    gamesSubtitle:
      "Drop or select a game folder to detect its executable and install OptiScaler in 1 click.",
    dropScanning: "Scanning game folder…",
    dropPrompt: "Drop your game folder here",
    dropSub: "or click to browse your computer",
    recentGames: "Recent games",
    changeCover: "Cover",
    launchGame: "Launch",
    openGame: "Open",
    removeRecent: "Remove from recents",

    backToGames: "← Back to library",
    addGameBtn: "+ ADD GAME",
    scanLibrariesBtn: "Scan Libraries",
    scanLibrariesTip: "Automatically detect installed games from Steam, Epic Games, Heroic, and Lutris.",
    scanModalTitle: "Scan Game Libraries",
    scanModalSubtitle: "Detect installed games from Steam, Epic Games, Heroic, and Lutris and import them with covers.",
    scanModalScanning: "Scanning installed game libraries…",
    scanModalEmpty: "No installed games were found in supported libraries (Steam, Epic, Heroic, Lutris).",
    scanModalSearchPlaceholder: "Filter discovered games…",
    scanModalSelectAllNew: "Select new",
    scanModalDeselectAll: "Deselect all",
    scanModalAlreadyAdded: "Already added",
    scanModalCoverFound: "Steam cover",
    scanModalImportBtn: (n: number) => `Import selected (${n})`,
    scanModalImporting: "Importing…",
    scanModalRescan: "Rescan",
    scanModalFoundCount: (total: number, added: number) =>
      `${total} found · ${added} already in library`,

    viewLogBtn: "View Log",
    viewLogTip: "Open quick OptiScaler.log viewer",
    logModalTitle: "OptiScaler.log",
    logModalAutoRefresh: "Auto-refresh (2s)",
    logModalRefresh: "Refresh",
    logModalCopy: "Copy log",
    logModalCopied: "Copied!",
    logModalSearchPlaceholder: "Filter lines…",
    logModalEmptyFile: "OptiScaler.log exists but is currently empty.",
    logModalNotFoundTitle: "OptiScaler.log does not exist yet",
    logModalNotFoundBody:
      "Launch the game at least once with OptiScaler installed to generate the log file in this folder.",
    logModalNoMatches: "No log lines match the current filter.",
    logModalTruncated: "Showing the last 2 MB of the log file.",
    logModalLinesCount: (shown: number, total: number) =>
      shown === total ? `${total} lines` : `${shown} of ${total} lines`,

    cardBadgeActive: "Active",
    cardBadgeDetected: "Detected",
    cardBadgeReady: "Ready",
    cardNoProxy: "No proxy",
    cardDefaultPreset: "Not installed",
    cardLastOpened: (date: string) => `Last: ${date}`,
    updateAllGamesBtn: "Update all games",
    updateAllGamesTip:
      "Propagate the latest cached versions to all registered games with OptiDeck installed, preserving each game's Proxy DLL and OptiScaler.ini.",
    updatingAllGames: "Updating games…",
    updateAllSummary: (u: number, s: number, f: number) =>
      `Update complete: ${u} updated, ${s} skipped (not installed)${f > 0 ? `, ${f} failed` : ""}.`,
    searchGamesPlaceholder: "Search games in your library…",
    gamesCount: (n: number) => (n === 1 ? "1 game" : `${n} games`),
    configureGameTip: "Configure OptiScaler",
    noSearchMatches: "No games match your search.",
    changeExe: "Change .exe...",
    changeExeTip: "Manually choose another executable (.exe) inside the game folder to launch.",
    customExeBadge: "Custom .exe",
    dllInstallFolderLabel: "DLL install folder:",
    changeGame: "Change game",
    statusClean: "Clean",
    statusInstalled: (ver: string) => `OptiScaler ${ver} installed`,
    statusPrev: "Previous install",
    reshadeDetected: "ReShade detected",
    antiCheatBadge: "Anti-Cheat",
    antiCheatWarningTitle: (list: string) => `Anti-Cheat detected: ${list}`,
    antiCheatWarningBody:
      "Injecting proxy DLLs or OptiScaler into Anti-Cheat protected games may prevent launching or trigger bans in online modes. Use only in offline/single-player modes.",
    proxyDll: "Proxy DLL",
    recommended: "recommended",
    inUse: "in use",
    quickPreset: "Quick preset",
    wineCopyLabel: "Proton / Steam (Linux)",
    copyWineOverridesBtn: "WINEDLLOVERRIDES",
    copyWineOverridesTip: (cmd: string) =>
      `Copy launch command for Steam / Heroic on Linux: ${cmd}`,
    copy: "Copy",
    copied: "Copied!",
    linuxLaunchDisabledLabel: "Launch via launcher",
    linuxLaunchDisabledTip:
      "On Linux, launch the game from Steam, Heroic, or Lutris so Proton/Wine applies the environment variables.",
    linuxLaunchBanner:
      "On Linux, launch the game directly from its launcher (Steam, Heroic, or Lutris) using the launch options or environment variables shown below.",
    launcherEnvGuideTitle: "Linux / Proton Launch Commands & Environment Variables",
    launcherTabSteam: "Steam (Launch Options)",
    launcherTabHeroic: "Heroic Games Launcher (Env Vars)",
    launcherCopyAllEnv: "Copy all",
    heroicNvapiWarnTitle: "Heroic Games Launcher: DXVK-NVAPI / DLSS support missing",
    heroicNvapiWarnBoth:
      "Read-only check: 'autoInstallDxvkNvapi' is not enabled in Heroic settings and nvapi64.dll was not found in the Wine prefix. Enable DXVK-NVAPI in Heroic's game settings for DLSS/NVAPI to work.",
    heroicNvapiWarnConfig:
      "Read-only check: 'autoInstallDxvkNvapi' is not enabled in Heroic settings for this game. Enable it in Heroic for full DLSS/NVAPI support.",
    heroicNvapiWarnDll:
      "Read-only check: nvapi64.dll was not found in drive_c/windows/system32 of the Wine prefix. Enable 'Auto Install/Update DXVK-NVAPI' in Heroic and launch the game once.",
    proxyHotSwapBadge: "Hot-swap ready",
    proxyHotSwapBtn: "Hot-swap .dll…",
    proxyHotSwapTip:
      "Replace the Proxy DLL binary directly in the game folder without uninstalling or touching the original backup.",
    dllHotSwapBtn: "Hot-swap .dll…",
    dllHotSwapTip:
      "Replace this DLL directly in the game folder without uninstalling or overwriting the clean backup.",
    dllHotSwappedNotice: (name: string) =>
      `✓ Hot-swap complete: ${name} (no reinstall needed)`,

    iniTitle: "Quick OptiScaler.ini Editor",
    iniScopeGame: "This Game (OptiScaler.ini)",
    iniScopeGlobal: "Global / Default Profile",
    iniGlobalHint:
      "This global profile is automatically applied to every new OptiScaler installation.",
    iniGameMissingHint:
      "OptiScaler.ini does not exist in this game yet. You can edit the Global Profile or create the file when saving.",
    iniApplyGlobalBtn: "Apply global to this game",
    iniSaveGlobal: "Save global profile",
    iniPresetsLabel: "INI Presets:",
    iniPresetQuality: "Quality",
    iniPresetPerfFg: "Performance FG",
    iniPresetDebug: "Debug / Benchmark",
    iniPresetMfgUnlocker: "MFG Unlocker",
    iniPresetUpscalerDlss: "Upscaler DLSS",
    iniPresetStreamlineDlss: "Streamline DLSS",
    iniOverlay: "Overlay Menu",
    iniShowFps: "Show FPS (ShowFps)",
    iniDxgiSpoof: "DXGI Spoof",
    iniStreamlineSpoof: "Streamline Spoofing",
    iniLoadAsiPlugins: "Load ASI Plugins",
    iniDx12Upscaler: "DX12 Upscaler",
    iniFgType: "Frame Gen (FGType)",
    iniHdr: "HDR",
    iniSharpnessToggle: "Sharpness",
    iniMenuKey: "Menu Key",
    iniFpsCap: "FPS Cap (0 = off)",
    iniSave: "Save INI",
    iniSaved: "Saved",
    iniSavedPresetsLabel: "Saved presets:",
    iniSavedPresetsEmpty: "No saved presets yet.",
    iniSavePresetPlaceholder: "Preset name (e.g. Cyberpunk FG)…",
    iniSavePresetBtn: "+ Save preset",
    iniApplyPresetTip: "Apply and save this preset in 1 click",
    iniRenamePresetTip: "Rename preset",
    iniDeletePresetTip: "Delete preset",
    iniRenameConfirm: "OK",
    iniRenameCancel: "Cancel",

    dllSelectorTitle: "Upscaler DLL Version Selector & Hot-Swap (A/B Testing)",
    dllSelectorSubtitle:
      "Store multiple local DLL versions or hot-swap a .dll directly into an installed game without uninstalling or touching the clean backup.",
    dllDefaultGlobal: "Default (global cache)",
    dllAddVersionBtn: "+ Add .dll",
    dllLabelPrompt: "Version label (e.g. 3.7.20):",
    dllPickTitle: (dllName: string) => `Select a ${dllName} file`,
    dllDeleteTip: "Delete this version from local vault",
    dllAppliedBadge: "A/B active",
    dllInjectedNotice: (name: string) => `✓ ${name} applied for this game`,

    conflictWarningTitle: "Potential hook conflict detected (non-blocking warning)",
    conflictWarningBody: (core: string, mods: string) =>
      `You are combining ${core} with Frame Generation / hook plugins (${mods}). Some custom builds or forks already ship built-in patches and may duplicate hooks (crashes or black screen). You can still install or uncheck redundant plugins.`,

    benchTitle: "Benchmark Comparator (CSV / JSON)",
    benchSubtitle:
      "Import MangoHud, CapFrameX, or MSI Afterburner captures to compare Avg FPS, 1% lows, 0.1% lows, and frametime side by side.",
    benchImportBtn: "+ Import CSV / JSON",
    benchClearAll: "Clear all",
    benchEmptyTitle: "Import 2 or more benchmark captures to compare side by side",
    benchEmptySub:
      "Supports MangoHud / MSI Afterburner CSV and CapFrameX JSON (as well as generic FPS/frametime CSV & JSON files).",
    benchAvgFps: "Avg FPS",
    benchLow1: "1% Lows",
    benchLow01: "0.1% Lows",
    benchFrametime: "Avg Frametime",
    benchSamples: (n: number) => `${n.toLocaleString()} samples`,
    benchBaseline: "Baseline",
    benchSetBaseline: "Set baseline",
    benchRenameTip: "Rename run",
    benchRemoveTip: "Remove run",
    benchMetricCol: "Metric",
    benchBestBadge: "Best",
    benchImportError: (file: string, err: string) => `Error in ${file}: ${err}`,

    modsReady: (n: number) => `Mods ready in cache (${n})`,
    missingFromPreset: (n: number) =>
      `${n} from preset not downloaded → Go to Downloads`,
    noCachedMods: "You have no mods downloaded in your local cache yet.",
    goToDownloads: "Go to Downloads & Cache",
    managedFiles: (n: number) => `${n} managed files via`,
    modsToCopy: (n: number) => (n === 1 ? "mod ready" : "mods ready"),
    toCopy: "to copy",
    installBtn: "Install (1 click)",
    installing: "Installing…",
    uninstallBtn: "Uninstall & restore (1 click)",
    uninstalling: "Restoring…",

    dlTitle: "Downloads & Cache",
    dlSubtitle:
      "Choose which mods to download to local cache before installing them into games.",
    selectAll: "Select all",
    uncheckAll: "Uncheck all",
    onlyRecommended: "Recommended only",
    downloadSelected: (n: number) => `Download selected (${n})`,
    downloadSelectedEmptyTip:
      "Select one or more mods to download or update.",
    downloading: "Downloading…",
    cacheFolder: "Cache folder:",
    cleanCacheBtn: "Clean cache",
    cleanCacheTip:
      "Remove temporary files (.part, .tmp, staging) and old versions no longer referenced by the current cache.",
    cleaningCache: "Cleaning…",
    cacheCleanedResult: (mb: string, files: number) =>
      `✓ ${mb} freed (${files} files)`,
    cacheAlreadyClean: "✓ Cache already clean",
    changeFolder: "Change folder…",
    changeFolderTip: "Choose which drive or folder stores your downloaded mod cache.",
    cacheTag: "Cached:",
    notDownloaded: "Not downloaded",
    latestTag: "Latest:",
    whatsNewBtn: "What's new",
    whatsNewTip: "View release notes (changelog) for this build",
    releaseNotesTitle: "Release notes",
    releaseNotesEmpty: "No release notes provided for this build.",
    openReleaseOnGithub: "Open release on GitHub ↗",
    updateAvailableBadge: "Update available",
    close: "Close",
    download: "Download",
    update: "Update",
    verify: "Verify",
    verifyTip: "Check GitHub for a newer release and verify the cached file's SHA-256 integrity.",
    reimport: "Re-import",
    importLocalBtn: "Import local",
    deleteCacheTip: "Remove from cache to free disk space",
    includeSetupBat: "Include installer",
    exportedOpen: "Exported · Open folder →",
    exportPortable: (n: number) => `Export portable pack (${n})…`,
    exporting: "Exporting…",

    addCustomModBtn: "+ Add custom mod",
    addCustomModTip: "Add a custom mod from a GitHub repository to your local list.",
    exportCustomModsBtn: "Export JSON",
    exportCustomModsTip: "Export your custom mods list to a custom_mods.json file.",
    importCustomModsBtn: "Import JSON",
    importCustomModsTip: "Import a custom_mods.json file and merge without overwriting sources.json or duplicating mods.",
    customModsExportedNotice: (n: number) => `✓ Exported ${n} mod${n === 1 ? "" : "s"}`,
    customModsImportedNotice: (imp: number, dup: number, inv: number) =>
      `✓ Imported ${imp}${dup > 0 ? ` · ${dup} duplicate${dup === 1 ? "" : "s"}` : ""}${inv > 0 ? ` · ${inv} invalid` : ""}`,
    removeCustomModTip: "Remove custom mod from your list",
    userCustomBadge: "User",
    customModModalTitle: "Add custom mod",
    customModModalSubtitle:
      "Connect any GitHub repository with releases to download, cache, and install it with OptiDeck.",
    customModNameLabel: "Display name",
    customModNamePlaceholder: "e.g. MyNewFG",
    customModRepoLabel: "GitHub repository",
    customModRepoPlaceholder: "owner/repo or https://github.com/owner/repo",
    customModRepoNormalized: (repo: string) => `Will be saved as: ${repo}`,
    customModTargetLabel: "Game destination folder (OptiScaler v10)",
    customModFilterLabel: "Asset filter (optional)",
    customModFilterPlaceholder: "e.g. .zip, .dll (empty = auto .zip/.7z/.dll)",
    customModFilterHint:
      "Leave empty to automatically detect the first .zip, .7z, or .dll asset in the release.",
    customModDescLabel: "Short description (optional)",
    customModDescPlaceholder: "Brief note on what this mod does…",
    customModCancel: "Cancel",
    customModSubmit: "Add mod",
    customModSaving: "Saving…",
    customModErrNameRequired: "Please enter a display name.",
    customModErrNameInvalid: "Display name must include at least one letter or number.",
    customModErrRepoRequired: "Please enter a GitHub repository (owner/repo or URL).",
    customModErrRepoInvalid:
      "Invalid format. Use 'owner/repo' or 'https://github.com/owner/repo'.",
    customModErrDuplicate: (name: string) =>
      `A mod with the name or ID '${name}' already exists.`,

    logTitle: "Activity Log",
    logSubtitle:
      "Live log of downloads, backups, installations, and errors.",
    copyAll: "Copy all",
    clear: "Clear",
    noLogs: "No events recorded yet.",
  },
} as const;

/** Traduce en tiempo real cualquier línea del Activity Log entre ES y EN. */
export function formatLogMessage(lang: Lang, line: LogLine): string {
  const p = (line.params ?? {}) as Record<string, string | number | boolean>;

  if (line.code) {
    switch (line.code) {
      case "game_loaded":
        return lang === "en"
          ? `Game loaded: ${p.exe}`
          : `Juego cargado: ${p.exe}`;
      case "game_exe_override_set":
        return lang === "en"
          ? `Main executable updated to ${p.exe}`
          : `Ejecutable principal actualizado a ${p.exe}`;
      case "game_exe_override_reset":
        return lang === "en"
          ? "Main executable reset to automatic detection"
          : "Ejecutable principal restablecido a detección automática";
      case "cache_dir":
        return lang === "en"
          ? `Cache directory: ${p.path}`
          : `Directorio de caché: ${p.path}`;
      case "checking_comp":
        return lang === "en"
          ? `Checking ${p.name} (${p.repo})...`
          : `Comprobando ${p.name} (${p.repo})...`;
      case "downloaded_comp":
        return lang === "en"
          ? `Downloaded ${p.name} ${p.tag} (${p.asset})`
          : `Descargado ${p.name} ${p.tag} (${p.asset})`;
      case "up_to_date_comp":
        return lang === "en"
          ? `${p.name} is already up to date (${p.tag})`
          : `${p.name} ya está al día (${p.tag})`;
      case "rate_limited":
        return STRINGS[lang].rateLimitBanner(Number(p.minutes ?? 60));
      case "cache_summary":
        return lang === "en"
          ? `Cache updated: ${p.downloaded} downloaded, ${p.skipped} unchanged, ${p.failed} failed`
          : `Caché actualizada: ${p.downloaded} descargados, ${p.skipped} sin cambios, ${p.failed} con error`;
      case "cache_deleted":
        return lang === "en"
          ? `Removed '${p.id}' from local cache (${p.mb} MB freed).`
          : `Eliminado '${p.id}' de la caché local (${p.mb} MB liberados).`;
      case "cache_cleaned":
        return lang === "en"
          ? `Cache cleanup complete: ${p.files} files and ${p.dirs} folders removed (${p.mb} MB freed).`
          : `Limpieza de caché completada: ${p.files} archivos y ${p.dirs} carpetas eliminados (${p.mb} MB liberados).`;
      case "cache_dir_updated":
        return lang === "en"
          ? `Cache folder updated: ${p.path}`
          : `Carpeta de caché actualizada: ${p.path}`;
      case "token_saved":
        return lang === "en"
          ? "GitHub Token saved (API limit raised to 5,000 req/hr)."
          : "GitHub Token guardado (límite ampliado a 5,000 req/h).";
      case "token_cleared":
        return lang === "en"
          ? "GitHub Token removed."
          : "GitHub Token eliminado.";
      case "custom_opti_saved":
        return lang === "en"
          ? `Custom OptiScaler.dll imported (${p.name}, ${p.mb} MB). It will be used when installing and exporting.`
          : `OptiScaler.dll custom importado (${p.name}, ${p.mb} MB). Se usará al instalar y exportar.`;
      case "custom_opti_cleared":
        return lang === "en"
          ? "Custom OptiScaler.dll disabled; official Nightly will be used."
          : "OptiScaler.dll custom desactivado; se usará la Nightly oficial.";
      case "opti_channel_changed":
        return lang === "en"
          ? `OptiScaler channel switched to ${p.label} (${p.repo}).`
          : `Canal de OptiScaler cambiado a ${p.label} (${p.repo}).`;
      case "using_custom_opti":
        return lang === "en"
          ? `Using custom OptiScaler.dll as ${p.proxy}`
          : `Usando OptiScaler.dll custom como ${p.proxy}`;
      case "custom_mod_added":
        return lang === "en"
          ? `Custom mod added: ${p.name} (${p.repo}).`
          : `Mod personalizado añadido: ${p.name} (${p.repo}).`;
      case "custom_mod_removed":
        return lang === "en"
          ? `Custom mod removed: ${p.name}.`
          : `Mod personalizado eliminado: ${p.name}.`;
      case "custom_mods_exported":
        return lang === "en"
          ? `Exported ${p.count} custom mods to ${p.path}.`
          : `Exportados ${p.count} mods personalizados en ${p.path}.`;
      case "custom_mods_imported":
        return lang === "en"
          ? `Imported custom_mods.json: ${p.imported} added, ${p.duplicates} duplicates skipped, ${p.invalid} invalid.`
          : `Importación de custom_mods.json: ${p.imported} añadidos, ${p.duplicates} duplicados omitidos, ${p.invalid} inválidos.`;
      case "update_all_games_summary":
        return lang === "en"
          ? `Batch update complete: ${p.updated} updated, ${p.skipped} skipped, ${p.failed} failed.`
          : `Actualización masiva completada: ${p.updated} actualizados, ${p.skipped} omitidos, ${p.failed} con error.`;
    }
  }

  if (lang === "es") return line.message;

  // Traducción automática de mensajes de progreso/instalación del backend cuando lang === "en"
  const msg = line.message;
  if (msg.startsWith("Juego cargado: ")) return msg.replace("Juego cargado: ", "Game loaded: ");
  if (msg.startsWith("Copiando ")) return msg.replace("Copiando ", "Copying ");
  if (msg.startsWith("Respaldando original: ")) return msg.replace("Respaldando original: ", "Backing up original: ");
  if (msg.startsWith("Eliminado ")) return msg.replace("Eliminado ", "Removed ");
  if (msg.startsWith("Restaurado ")) return msg.replace("Restaurado ", "Restored ");
  if (msg === "Escribiendo _opti_manifest.json") return "Writing _opti_manifest.json";
  if (msg.startsWith("Exportando OptiScaler Portable en ")) return msg.replace("Exportando OptiScaler Portable en ", "Exporting OptiScaler Portable to ");
  if (msg.startsWith("Exportando ")) return msg.replace("Exportando ", "Exporting ");
  if (msg === "Generando setup_windows.bat") return "Generating setup_windows.bat";
  if (msg === "── Resumen de exportación portable ──") return "── Portable export summary ──";
  if (msg.startsWith("  Carpetas → ")) return msg.replace("  Carpetas → ", "  Folders → ").replace("raíz:", "root:");
  if (msg.startsWith("Pack portable exportado en ")) {
    return msg
      .replace("Pack portable exportado en ", "Portable pack exported to ")
      .replace(" archivos,", " files,");
  }
  if (msg.startsWith("Preparando ")) return msg.replace("Preparando ", "Staging ");
  if (msg.startsWith("Instalando ")) {
    return msg
      .replace("Instalando ", "Installing ")
      .replace(" archivos (", " files (")
      .replace(" componentes) con proxy ", " components) with proxy ");
  }
  if (msg.startsWith("Instalación completada: ")) {
    return msg
      .replace("Instalación completada: ", "Installation complete: ")
      .replace(" archivos (", " files (")
      .replace(" respaldados).", " backed up).");
  }
  if (msg.startsWith("Desinstalando de ")) return msg.replace("Desinstalando de ", "Uninstalling from ");
  if (msg.startsWith("Desinstalado: ")) {
    return msg
      .replace("Desinstalado: ", "Uninstalled: ")
      .replace(" eliminados, ", " removed, ")
      .replace(" originales restaurados.", " originals restored.");
  }
  if (msg.startsWith("Lanzando ")) return msg.replace("Lanzando ", "Launching ");
  if (msg.startsWith("OptiScaler.ini guardado ")) return msg.replace("OptiScaler.ini guardado ", "OptiScaler.ini saved ");
  if (msg.startsWith("Importado local: ")) return msg.replace("Importado local: ", "Imported locally: ");
  if (msg.startsWith("No se reconocieron mods locales en ")) return msg.replace("No se reconocieron mods locales en ", "No local mods recognized in ");
  if (msg.startsWith("Omitido ")) return msg.replace("Omitido ", "Skipped ");
  if (msg.startsWith("Juego: ")) return msg.replace("Juego: ", "Game: ").replace(" componentes seleccionados)", " components selected)");
  if (msg.includes("Rollback completado")) return "Rollback completed: game folder restored.";
  return msg;
}
