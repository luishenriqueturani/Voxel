import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

export const MODEL_PROGRESS_EVENT = "model://progress";
export const MODEL_MOVE_EVENT = "model://move-progress";

export type DownloadProgress = {
  modelId: string;
  received: number;
  total: number;
  phase?: "download" | "verify";
};

export type ListedReason = {
  code: string;
  requiredBytes?: number | null;
  availableBytes?: number | null;
  provenBytes?: number | null;
};

export type ListedModel = {
  id: string;
  name: string;
  license: string;
  bytes: number;
  filename: string;
  installed: boolean;
  catalog: boolean;
  compatibility: "compatible" | "caveat" | "incompatible";
  reason: ListedReason | null;
  architecture: string | null;
  kind: string;
  family?: string | null;
  path: string | null;
};

function isModel(value: unknown): value is ListedModel {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const model = value as ListedModel;
  return (
    typeof model.id === "string" &&
    typeof model.name === "string" &&
    typeof model.filename === "string" &&
    typeof model.compatibility === "string"
  );
}

export async function loadModels(): Promise<ListedModel[]> {
  if (!isTauri()) {
    return [];
  }
  const value = await invoke("list_models");
  return Array.isArray(value) ? value.filter(isModel) : [];
}

export function progressFrom(value: unknown): DownloadProgress | null {
  if (typeof value !== "object" || value === null) {
    return null;
  }
  const progress = value as DownloadProgress;
  if (
    typeof progress.modelId !== "string" ||
    typeof progress.received !== "number" ||
    typeof progress.total !== "number"
  ) {
    return null;
  }
  const phase =
    progress.phase === "download" || progress.phase === "verify" ? progress.phase : undefined;
  return {
    modelId: progress.modelId,
    received: progress.received,
    total: progress.total,
    ...(phase === undefined ? {} : { phase }),
  };
}

export function listenToDownloadProgress(
  onProgress: (progress: DownloadProgress) => void,
): Promise<() => void> {
  if (!isTauri()) {
    return Promise.resolve(() => undefined);
  }
  return listen(MODEL_PROGRESS_EVENT, (event) => {
    const progress = progressFrom(event.payload);
    if (progress) {
      onProgress(progress);
    }
  });
}

export type MoveProgress = {
  received: number;
  total: number;
};

export function moveProgressFrom(value: unknown): MoveProgress | null {
  if (typeof value !== "object" || value === null) {
    return null;
  }
  const progress = value as MoveProgress;
  if (typeof progress.received !== "number" || typeof progress.total !== "number") {
    return null;
  }
  return { received: progress.received, total: progress.total };
}

export function listenToMoveProgress(
  onProgress: (progress: MoveProgress) => void,
): Promise<() => void> {
  if (!isTauri()) {
    return Promise.resolve(() => undefined);
  }
  return listen(MODEL_MOVE_EVENT, (event) => {
    const progress = moveProgressFrom(event.payload);
    if (progress) {
      onProgress(progress);
    }
  });
}

export type HubPart = {
  repo: string;
  filename: string;
  bytes: number;
  sha256: string;
  role: string;
  shardIndex: number | null;
  shardCount: number | null;
};

export type HubPackage = {
  repo: string;
  name: string;
  folder: string;
  license: string;
  gated: boolean;
  opener: string;
  directory: boolean;
  marker: string;
  parts: HubPart[];
  extras?: string;
  thumbnail?: string;
};

function isHubPart(value: unknown): value is HubPart {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const part = value as HubPart;
  return (
    typeof part.repo === "string" &&
    typeof part.filename === "string" &&
    typeof part.bytes === "number" &&
    typeof part.sha256 === "string" &&
    typeof part.role === "string" &&
    (part.shardIndex === null || typeof part.shardIndex === "number") &&
    (part.shardCount === null || typeof part.shardCount === "number")
  );
}

function isHubPackage(value: unknown): value is HubPackage {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const pkg = value as HubPackage;
  return (
    typeof pkg.repo === "string" &&
    typeof pkg.name === "string" &&
    typeof pkg.folder === "string" &&
    typeof pkg.license === "string" &&
    typeof pkg.gated === "boolean" &&
    typeof pkg.opener === "string" &&
    typeof pkg.directory === "boolean" &&
    typeof pkg.marker === "string" &&
    Array.isArray(pkg.parts) &&
    pkg.parts.every(isHubPart)
  );
}

export async function searchHubModels(
  query: string,
  kind: "all" | "2d" | "3d" = "all",
): Promise<HubPackage[]> {
  if (!isTauri()) {
    return [];
  }
  const value = await invoke("search_hub_models", { query, kind });
  return Array.isArray(value) ? value.filter(isHubPackage) : [];
}

export async function downloadHubModel(
  part: HubPart,
  pkg: HubPackage,
  library = "",
): Promise<void> {
  if (!isTauri()) {
    return;
  }
  await invoke("download_hub_model", {
    choice: {
      repo: part.repo,
      filename: part.filename,
      packageName: pkg.name,
      opener: pkg.opener,
      directory: pkg.directory,
      marker: pkg.marker,
      parts: pkg.parts.map((item) => item.filename),
      library,
    },
  });
}

export async function downloadModel(modelId: string, confirmed: boolean): Promise<void> {
  if (!isTauri()) {
    return;
  }
  await invoke("download_model", { modelId, confirmed });
}

export async function removeModel(filename: string): Promise<void> {
  if (!isTauri()) {
    return;
  }
  await invoke("remove_model", { filename });
}

export async function moveModel(filename: string, library: string): Promise<void> {
  if (!isTauri()) {
    return;
  }
  await invoke("move_model", { filename, library });
}

export type ModelsLibraries = {
  primary: string;
  extra: string[];
};

function isLibraries(value: unknown): value is ModelsLibraries {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const listed = value as ModelsLibraries;
  return typeof listed.primary === "string" && Array.isArray(listed.extra);
}

export async function modelsDirectory(): Promise<string | null> {
  if (!isTauri()) {
    return null;
  }
  const value = await invoke("models_directory");
  return typeof value === "string" ? value : null;
}

export async function listModelsLibraries(): Promise<ModelsLibraries> {
  if (!isTauri()) {
    return { primary: "", extra: [] };
  }
  const value = await invoke("list_models_libraries");
  return isLibraries(value) ? value : { primary: "", extra: [] };
}

export async function addModelsLibrary(path: string): Promise<ModelsLibraries> {
  if (!isTauri()) {
    return { primary: path, extra: [] };
  }
  const value = await invoke("add_models_library", { path });
  return isLibraries(value) ? value : { primary: "", extra: [] };
}

export async function forgetModelsLibrary(path: string): Promise<ModelsLibraries> {
  if (!isTauri()) {
    return { primary: "", extra: [] };
  }
  const value = await invoke("forget_models_library", { path });
  return isLibraries(value) ? value : { primary: "", extra: [] };
}

export async function recommendModelsLibrary(
  hint: string,
  library?: string,
): Promise<string | null> {
  if (!isTauri()) {
    return null;
  }
  const value = await invoke("recommend_models_library", {
    hint,
    library: library ?? null,
  });
  return typeof value === "string" ? value : null;
}

export async function pickModelsDirectory(title: string): Promise<string | null> {
  if (!isTauri()) {
    return null;
  }
  const selected = await open({ directory: true, multiple: false, title });
  return typeof selected === "string" ? selected : null;
}

export async function setModelsDirectory(path: string, moveFiles: boolean): Promise<string | null> {
  if (!isTauri()) {
    return path;
  }
  const value = await invoke("set_models_directory", { path, moveFiles });
  return typeof value === "string" ? value : null;
}

export async function importLocalModel(): Promise<boolean> {
  if (!isTauri()) {
    return false;
  }
  const selected = await open({
    multiple: false,
    filters: [{ name: "Modelo", extensions: ["safetensors", "gguf"] }],
  });
  if (typeof selected !== "string") {
    return false;
  }
  await invoke("import_model", { path: selected });
  return true;
}
