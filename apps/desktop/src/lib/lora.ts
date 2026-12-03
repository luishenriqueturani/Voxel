export type LoraPick = {
  id: string;
  strength: number;
};

export const LORA_MAX = 4;
export const LORA_STRENGTH_DEFAULT = 1;

type LoraSource = {
  id: string;
  name: string;
  filename?: string;
  kind?: string;
  family?: string | null;
  installed?: boolean;
};

export type LoraChoice = { id: string; name: string; compatible: boolean };

export function clampLoraStrength(value: number): number {
  if (!Number.isFinite(value)) {
    return LORA_STRENGTH_DEFAULT;
  }
  return Math.min(2, Math.max(0, Math.round(value * 20) / 20));
}

export function isLoraFile(model: LoraSource): boolean {
  if (model.kind !== undefined) {
    return model.kind === "lora";
  }
  const haystack = `${model.id} ${model.filename ?? ""} ${model.name}`.toLocaleLowerCase();
  return haystack.includes("lora");
}

export function familyOf(
  library: readonly { id: string; family?: string | null }[],
  modelId: string,
): string | null {
  return library.find((model) => model.id === modelId)?.family ?? null;
}

export function selectableLoras(
  library: readonly LoraSource[],
  modelFamily: string | null = null,
): LoraChoice[] {
  return library
    .filter((model) => model.installed !== false && isLoraFile(model))
    .map((model) => ({
      id: model.id,
      name: model.name,
      compatible: modelFamily === null || model.family == null || model.family === modelFamily,
    }));
}

export function normalizeLoras(picks: readonly LoraPick[] | undefined): LoraPick[] {
  if (picks === undefined) {
    return [];
  }
  const seen = new Set<string>();
  const next: LoraPick[] = [];
  for (const pick of picks) {
    if (pick.id.trim() === "" || seen.has(pick.id)) {
      continue;
    }
    seen.add(pick.id);
    next.push({ id: pick.id, strength: clampLoraStrength(pick.strength) });
    if (next.length >= LORA_MAX) {
      break;
    }
  }
  return next;
}

export function inheritLoras(
  itemLoras: readonly LoraPick[] | undefined,
  flowLoras: readonly LoraPick[] | undefined,
): LoraPick[] {
  if (itemLoras !== undefined) {
    return normalizeLoras(itemLoras);
  }
  return normalizeLoras(flowLoras);
}

export function addLora(picks: readonly LoraPick[], id: string): LoraPick[] {
  if (id.trim() === "") {
    return normalizeLoras(picks);
  }
  return normalizeLoras([...picks, { id, strength: LORA_STRENGTH_DEFAULT }]);
}
