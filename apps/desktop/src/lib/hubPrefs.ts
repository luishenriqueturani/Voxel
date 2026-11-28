export type HubKind = "all" | "2d" | "3d";

export const HUB_KIND_KEY = "voxel.hubKind";
export const HUB_SEARCHES_KEY = "voxel.hubSearches";

const MAX_SEARCHES = 5;

export function loadHubKind(): HubKind {
  const stored = localStorage.getItem(HUB_KIND_KEY);
  return stored === "2d" || stored === "3d" || stored === "all" ? stored : "all";
}

export function saveHubKind(kind: HubKind): void {
  localStorage.setItem(HUB_KIND_KEY, kind);
}

export function loadHubSearches(): string[] {
  const raw = localStorage.getItem(HUB_SEARCHES_KEY);
  if (raw === null) {
    return [];
  }
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) {
      return [];
    }
    return parsed
      .filter((item): item is string => typeof item === "string" && item.trim() !== "")
      .slice(0, MAX_SEARCHES);
  } catch {
    return [];
  }
}

export function rememberHubSearch(term: string): string[] {
  const trimmed = term.trim();
  if (trimmed === "") {
    return loadHubSearches();
  }
  const next = [trimmed, ...loadHubSearches().filter((item) => item !== trimmed)].slice(
    0,
    MAX_SEARCHES,
  );
  localStorage.setItem(HUB_SEARCHES_KEY, JSON.stringify(next));
  return next;
}
