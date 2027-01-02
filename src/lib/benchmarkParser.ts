import type { BenchmarkRun } from "../types/catalog";

function stripExtension(name: string): string {
  return name.replace(/\.(csv|json|hml|txt)$/i, "");
}

function makeId(): string {
  return `bm-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
}

function percentileLowFromFps(sortedAscFps: number[], fraction: number): number {
  if (sortedAscFps.length === 0) return 0;
  const idx = Math.max(
    0,
    Math.min(sortedAscFps.length - 1, Math.floor(sortedAscFps.length * fraction))
  );
  return sortedAscFps[idx];
}

function computeStatsFromFrametimesMs(frametimesMs: number[]): {
  avgFps: number;
  low1Fps: number;
  low01Fps: number;
  avgFrametimeMs: number;
  samples: number;
} {
  const valid = frametimesMs.filter((ms) => Number.isFinite(ms) && ms > 0.05 && ms < 10000);
  if (valid.length === 0) {
    throw new Error("No se encontraron valores válidos de frametime.");
  }
  const sum = valid.reduce((a, b) => a + b, 0);
  const avgFrametimeMs = sum / valid.length;
  const avgFps = avgFrametimeMs > 0 ? 1000 / avgFrametimeMs : 0;

  // Para 1% y 0.1% lows: los frametimes más altos (99º y 99.9º percentil) equivalen a los FPS más bajos
  const sortedDesc = [...valid].sort((a, b) => b - a);
  const idx1 = Math.max(0, Math.min(sortedDesc.length - 1, Math.floor(sortedDesc.length * 0.01)));
  const idx01 = Math.max(
    0,
    Math.min(sortedDesc.length - 1, Math.floor(sortedDesc.length * 0.001))
  );
  const low1Fps = 1000 / sortedDesc[idx1];
  const low01Fps = 1000 / sortedDesc[idx01];

  return {
    avgFps,
    low1Fps,
    low01Fps,
    avgFrametimeMs,
    samples: valid.length,
  };
}

function computeStatsFromFps(fpsValues: number[], frametimeValues?: number[]): {
  avgFps: number;
  low1Fps: number;
  low01Fps: number;
  avgFrametimeMs: number;
  samples: number;
} {
  const validFps = fpsValues.filter((v) => Number.isFinite(v) && v > 0 && v < 10000);
  if (validFps.length === 0) {
    throw new Error("No se encontraron valores válidos de FPS.");
  }
  const avgFps = validFps.reduce((a, b) => a + b, 0) / validFps.length;
  const sortedAsc = [...validFps].sort((a, b) => a - b);
  const low1Fps = percentileLowFromFps(sortedAsc, 0.01);
  const low01Fps = percentileLowFromFps(sortedAsc, 0.001);

  const validFt = (frametimeValues ?? []).filter(
    (ms) => Number.isFinite(ms) && ms > 0.05 && ms < 10000
  );
  const avgFrametimeMs =
    validFt.length > 0
      ? validFt.reduce((a, b) => a + b, 0) / validFt.length
      : avgFps > 0
        ? 1000 / avgFps
        : 0;

  return {
    avgFps,
    low1Fps,
    low01Fps,
    avgFrametimeMs,
    samples: validFps.length,
  };
}

function parseJsonBenchmark(fileName: string, raw: string): BenchmarkRun {
  const data = JSON.parse(raw);

  // 1. CapFrameX JSON: { Info?: { GameName, Comment }, Runs: [{ CaptureData: { MsBetweenPresents: number[] } }] }
  if (data && typeof data === "object" && Array.isArray(data.Runs)) {
    const allMs: number[] = [];
    for (const run of data.Runs) {
      const msArr =
        run?.CaptureData?.MsBetweenPresents ??
        run?.CaptureData?.msBetweenPresents ??
        run?.MsBetweenPresents;
      if (Array.isArray(msArr)) {
        for (const n of msArr) {
          const val = Number(n);
          if (Number.isFinite(val) && val > 0) allMs.push(val);
        }
      }
    }
    if (allMs.length > 0) {
      const stats = computeStatsFromFrametimesMs(allMs);
      const gameName = data.Info?.GameName || data.Info?.ProcessName;
      const comment = data.Info?.Comment;
      const label = [gameName, comment].filter(Boolean).join(" · ") || stripExtension(fileName);
      return {
        id: makeId(),
        label,
        fileName,
        source: "CapFrameX",
        ...stats,
        importedAt: Date.now(),
      };
    }
  }

  // 2. JSON con resumen directo (ej. { avg_fps, low_1, low_01, frametime } o CapFrameX summary)
  if (data && typeof data === "object" && !Array.isArray(data)) {
    const avg = Number(
      data.avgFps ??
        data.avg_fps ??
        data.average_fps ??
        data.Average ??
        data.fps_avg ??
        data.fps
    );
    if (Number.isFinite(avg) && avg > 0) {
      const low1 = Number(
        data.low1Fps ??
          data.low_1 ??
          data.one_percent_low ??
          data.P1 ??
          data.OnePercentLowIntegral ??
          avg * 0.75
      );
      const low01 = Number(
        data.low01Fps ??
          data.low_01 ??
          data.point_one_percent_low ??
          data.P0_1 ??
          data.ZeroDotOnePercentLowIntegral ??
          low1 * 0.85
      );
      const ft = Number(
        data.avgFrametimeMs ??
          data.frametime_ms ??
          data.frametime ??
          data.avg_frametime ??
          1000 / avg
      );
      return {
        id: makeId(),
        label: String(data.label || data.name || stripExtension(fileName)),
        fileName,
        source: "JSON",
        avgFps: avg,
        low1Fps: Number.isFinite(low1) ? low1 : avg,
        low01Fps: Number.isFinite(low01) ? low01 : low1,
        avgFrametimeMs: Number.isFinite(ft) ? ft : 1000 / avg,
        samples: Number(data.samples) || 1,
        importedAt: Date.now(),
      };
    }

    // Objeto con arrays { frametimes: [...], fps: [...] }
    if (Array.isArray(data.frametimes) && data.frametimes.length > 0) {
      const stats = computeStatsFromFrametimesMs(data.frametimes.map(Number));
      return {
        id: makeId(),
        label: String(data.label || data.name || stripExtension(fileName)),
        fileName,
        source: "JSON",
        ...stats,
        importedAt: Date.now(),
      };
    }
    if (Array.isArray(data.fps) && data.fps.length > 0) {
      const stats = computeStatsFromFps(data.fps.map(Number));
      return {
        id: makeId(),
        label: String(data.label || data.name || stripExtension(fileName)),
        fileName,
        source: "JSON",
        ...stats,
        importedAt: Date.now(),
      };
    }
  }

  // 3. Array JSON de registros [{ fps, frametime }, ...]
  if (Array.isArray(data) && data.length > 0) {
    const fpsArr: number[] = [];
    const ftArr: number[] = [];
    for (const row of data) {
      if (row && typeof row === "object") {
        const ft = Number(
          row.frametime ?? row.frametime_ms ?? row.MsBetweenPresents ?? row.ms
        );
        const fps = Number(row.fps ?? row.FPS ?? row.framerate);
        if (Number.isFinite(ft) && ft > 0) ftArr.push(ft);
        if (Number.isFinite(fps) && fps > 0) fpsArr.push(fps);
      }
    }
    if (ftArr.length > 0) {
      return {
        id: makeId(),
        label: stripExtension(fileName),
        fileName,
        source: "JSON",
        ...computeStatsFromFrametimesMs(ftArr),
        importedAt: Date.now(),
      };
    }
    if (fpsArr.length > 0) {
      return {
        id: makeId(),
        label: stripExtension(fileName),
        fileName,
        source: "JSON",
        ...computeStatsFromFps(fpsArr),
        importedAt: Date.now(),
      };
    }
  }

  throw new Error("Formato JSON no reconocido (esperado CapFrameX o métricas de FPS/frametime).");
}

function splitCsvLine(line: string, delimiter: string): string[] {
  const fields: string[] = [];
  let current = "";
  let inQuotes = false;

  for (let i = 0; i < line.length; i++) {
    const ch = line[i];
    if (ch === '"') {
      if (inQuotes && line[i + 1] === '"') {
        current += '"';
        i++;
      } else {
        inQuotes = !inQuotes;
      }
    } else if (ch === delimiter && !inQuotes) {
      fields.push(current.trim());
      current = "";
    } else {
      current += ch;
    }
  }
  fields.push(current.trim());
  return fields;
}

function parseCsvBenchmark(fileName: string, raw: string): BenchmarkRun {
  const lines = raw
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.length > 0);

  if (lines.length < 2) {
    throw new Error("El archivo CSV no contiene suficientes filas.");
  }

  const firstFew = lines.slice(0, 6).join("\n").toLowerCase();
  const isMangoHud =
    firstFew.includes("os,cpu,gpu") ||
    firstFew.includes("fps,frametime") ||
    firstFew.includes("cpu_load");
  const isAfterburner =
    firstFew.includes("msi afterburner") ||
    firstFew.includes("rivatuner") ||
    firstFew.includes("frametime") && firstFew.includes("framerate");

  // Detectar delimitador (',' o ';')
  const sampleLine = lines.find((l) => l.includes(",") || l.includes(";")) ?? lines[0];
  const delimiter =
    sampleLine.split(";").length > sampleLine.split(",").length ? ";" : ",";

  // Buscar la fila de cabecera que contenga fps/framerate o frametime/msbetweenpresents
  let headerIdx = -1;
  let fpsCol = -1;
  let ftCol = -1;
  let headerCols: string[] = [];

  for (let i = 0; i < Math.min(lines.length, 25); i++) {
    const rawCols = splitCsvLine(lines[i], delimiter);
    const cols = rawCols.map((c) => c.toLowerCase());
    const foundFps = cols.findIndex(
      (c) =>
        c === "fps" ||
        c === "framerate" ||
        c === "avg fps" ||
        c === "average framerate" ||
        c.includes("framerate")
    );
    const foundFt = cols.findIndex(
      (c) =>
        c === "frametime" ||
        c === "frametime_ms" ||
        c === "frametime (ms)" ||
        c === "msbetweenpresents" ||
        c.includes("frametime")
    );
    if (foundFps !== -1 || foundFt !== -1) {
      headerIdx = i;
      fpsCol = foundFps;
      ftCol = foundFt;
      headerCols = rawCols;
      break;
    }
  }

  if (headerIdx === -1) {
    throw new Error(
      "No se encontraron columnas 'fps' / 'framerate' o 'frametime' en el CSV."
    );
  }

  const fpsValues: number[] = [];
  const ftValues: number[] = [];

  for (let i = headerIdx + 1; i < lines.length; i++) {
    const cols = splitCsvLine(lines[i], delimiter);
    if (ftCol !== -1 && cols[ftCol] !== undefined) {
      const v = Number(cols[ftCol].replace(",", "."));
      if (Number.isFinite(v) && v > 0) ftValues.push(v);
    }
    if (fpsCol !== -1 && cols[fpsCol] !== undefined) {
      const v = Number(cols[fpsCol].replace(",", "."));
      if (Number.isFinite(v) && v > 0) fpsValues.push(v);
    }
  }

  const source: BenchmarkRun["source"] = isMangoHud
    ? "MangoHud"
    : isAfterburner
      ? "MSI Afterburner"
      : "CSV";

  if (ftValues.length === 0 && fpsValues.length === 0) {
    const attempted: string[] = [];
    if (ftCol !== -1) {
      attempted.push(`frametime ('${headerCols[ftCol] ?? `#${ftCol}`}')`);
    }
    if (fpsCol !== -1) {
      attempted.push(`FPS ('${headerCols[fpsCol] ?? `#${fpsCol}`}')`);
    }
    throw new Error(
      `No se encontraron valores numéricos válidos en las columnas intentadas: ${attempted.join(", ")}.`
    );
  }

  // Preferir frametimes si hay suficientes muestras (más preciso para 1% / 0.1% lows)
  const stats =
    ftValues.length >= 10
      ? computeStatsFromFrametimesMs(ftValues)
      : fpsValues.length > 0
        ? computeStatsFromFps(fpsValues, ftValues)
        : computeStatsFromFrametimesMs(ftValues);

  return {
    id: makeId(),
    label: stripExtension(fileName),
    fileName,
    source,
    ...stats,
    importedAt: Date.now(),
  };
}

export function parseBenchmarkFile(fileName: string, rawContent: string): BenchmarkRun {
  const trimmed = rawContent.trim();
  if (!trimmed) {
    throw new Error(`El archivo '${fileName}' está vacío.`);
  }
  const lowerName = fileName.toLowerCase();
  if (lowerName.endsWith(".json") || trimmed.startsWith("{") || trimmed.startsWith("[")) {
    return parseJsonBenchmark(fileName, trimmed);
  }
  return parseCsvBenchmark(fileName, trimmed);
}
