export type CfgRange = {
  min: number;
  max: number;
  step: number;
};

export function cfgRange(family: string | null | undefined): CfgRange {
  switch (family) {
    case "qwen":
    case "flux":
      return { min: 1, max: 4, step: 0.5 };
    case "sdxl":
      return { min: 4, max: 8, step: 0.5 };
    case "sd15":
      return { min: 5, max: 12, step: 0.5 };
    default:
      return { min: 0, max: 30, step: 0.5 };
  }
}

export function clampCfg(family: string | null | undefined, value: number): number {
  const { min, max, step } = cfgRange(family);
  if (!Number.isFinite(value)) {
    return min;
  }
  const snapped = Math.round(value / step) * step;
  const clamped = Math.min(max, Math.max(min, snapped));
  return Math.round(clamped * 10) / 10;
}

export function maskCfgInput(
  raw: string,
  family: string | null | undefined,
): { draft: string; commit: number | null } {
  const { min, max } = cfgRange(family);
  const trimmed = raw.trim();
  if (trimmed === "" || trimmed === ".") {
    return { draft: trimmed, commit: null };
  }
  if (/^\d+\.$/.test(trimmed)) {
    const whole = Number(trimmed.slice(0, -1));
    if (whole > max) {
      return { draft: String(max), commit: max };
    }
    return { draft: trimmed, commit: null };
  }
  const value = Number(trimmed);
  if (!Number.isFinite(value)) {
    return { draft: String(min), commit: min };
  }
  if (value > max) {
    return { draft: String(max), commit: max };
  }
  if (value < min) {
    return { draft: trimmed, commit: null };
  }
  return { draft: trimmed, commit: clampCfg(family, value) };
}
