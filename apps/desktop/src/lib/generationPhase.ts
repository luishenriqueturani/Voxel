export const GENERATION_PHASES = ["engine", "model", "prompt", "sample"] as const;

export type GenerationPhase = (typeof GENERATION_PHASES)[number];

export function asGenerationPhase(value: string | null | undefined): GenerationPhase | null {
  if (value === "engine" || value === "model" || value === "prompt" || value === "sample") {
    return value;
  }
  return null;
}

export function phasePercent(phase: GenerationPhase | null, step: number, total: number): number {
  if (phase === "engine") {
    return 12;
  }
  if (phase === "model") {
    return 38;
  }
  if (phase === "prompt") {
    return 68;
  }
  if (total <= 0) {
    return 0;
  }
  return Math.min(100, Math.max(0, Math.round((step / total) * 100)));
}
