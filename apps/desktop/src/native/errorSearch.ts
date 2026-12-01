import { invoke, isTauri } from "@tauri-apps/api/core";

export type SearchHit = {
  title: string;
  source: string;
  url: string;
};

export type SearchOutcome = {
  hits: SearchHit[];
  canOpinion: boolean;
};

export type ErrorOpinion = {
  causa: string;
  driver: string;
  acao: string;
  confianca: string;
};

export async function searchError(query: string): Promise<SearchOutcome | null> {
  if (!isTauri()) {
    return null;
  }
  const value = await invoke("search_error", { query });
  return isOutcome(value) ? value : null;
}

export async function requestErrorOpinion(
  log: string,
  hits: SearchHit[],
): Promise<ErrorOpinion | null> {
  if (!isTauri()) {
    return null;
  }
  const value = await invoke("error_opinion", { log, hits });
  return isOpinion(value) ? value : null;
}

function isHit(value: unknown): value is SearchHit {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const hit = value as SearchHit;
  return (
    typeof hit.title === "string" && typeof hit.source === "string" && typeof hit.url === "string"
  );
}

function isOutcome(value: unknown): value is SearchOutcome {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const outcome = value as SearchOutcome;
  return (
    Array.isArray(outcome.hits) &&
    outcome.hits.every(isHit) &&
    typeof outcome.canOpinion === "boolean"
  );
}

function isOpinion(value: unknown): value is ErrorOpinion {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const opinion = value as ErrorOpinion;
  return (
    typeof opinion.causa === "string" &&
    typeof opinion.driver === "string" &&
    typeof opinion.acao === "string" &&
    typeof opinion.confianca === "string"
  );
}
