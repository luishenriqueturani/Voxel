import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { UpscaleScale, UpscaleStyle } from "../lib/edit";
import { imageSrc } from "./generation";

export const UPSCALE_EVENT = "upscale://progress";

export type UpscaleResult = {
  src: string | null;
  path: string;
  folder: boolean;
  count: number;
  transparent: boolean;
};

type NativeResult = {
  path: string;
  folder: boolean;
  count: number;
  preview?: string | null;
  mime?: string | null;
  transparent: boolean;
};

function isResult(value: unknown): value is NativeResult {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const result = value as NativeResult;
  return (
    typeof result.path === "string" &&
    typeof result.folder === "boolean" &&
    typeof result.count === "number" &&
    typeof result.transparent === "boolean"
  );
}

function hasPath(value: string | null | undefined): value is string {
  return typeof value === "string" && value.trim() !== "";
}

/** Só pergunta o destino quando não há pasta padrão nem um arquivo já escolhido. */
export function shouldAskUpscaleDest(
  dest: string | null | undefined,
  defaultDir: string | null | undefined,
): boolean {
  return !hasPath(dest) && !hasPath(defaultDir);
}

export function resolvedUpscaleDest(
  source: string,
  scale: UpscaleScale,
  folder: boolean,
  dest?: string | null,
  defaultDir?: string | null,
): string {
  if (hasPath(dest)) {
    return dest.trim();
  }
  return defaultUpscaleDest(source, scale, folder, defaultDir);
}

export function defaultUpscaleDest(
  source: string,
  scale: UpscaleScale,
  folder: boolean,
  defaultDir?: string | null,
): string {
  const trimmed = source.replace(/\/+$/, "");
  const destRoot = defaultDir?.replace(/\/+$/, "") || null;
  if (folder) {
    return `${destRoot ?? trimmed}/upscale_${scale}x`;
  }
  const slash = trimmed.lastIndexOf("/");
  const file = slash >= 0 ? trimmed.slice(slash + 1) : trimmed;
  const dot = file.lastIndexOf(".");
  const stem = dot > 0 ? file.slice(0, dot) : file;
  const dir = destRoot === null ? (slash >= 0 ? trimmed.slice(0, slash + 1) : "") : `${destRoot}/`;
  return `${dir}${stem}_${scale}x.png`;
}

export async function pickUpscaleFolder(title: string): Promise<string | null> {
  if (!isTauri()) {
    return null;
  }
  const selected = await open({ title, directory: true, multiple: false });
  return typeof selected === "string" ? selected : null;
}

export async function pickUpscaleDest(
  title: string,
  source: string,
  scale: UpscaleScale,
  folder: boolean,
  current?: string | null,
  defaultDir?: string | null,
): Promise<string | null> {
  if (!isTauri()) {
    return null;
  }
  const defaultPath =
    current !== null && current !== undefined && current !== ""
      ? current
      : defaultUpscaleDest(source, scale, folder, defaultDir);
  if (folder) {
    const selected = await open({ title, directory: true, multiple: false, defaultPath });
    return typeof selected === "string" ? selected : null;
  }
  const selected = await save({
    title,
    defaultPath,
    filters: [{ name: "PNG", extensions: ["png"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function upscaleImages(
  source: string,
  style: UpscaleStyle,
  scale: UpscaleScale,
  onProgress: (percent: number) => void,
  output?: string | null,
): Promise<UpscaleResult | null> {
  if (!isTauri()) {
    return null;
  }
  const stop = await listen<{ percent?: unknown }>(UPSCALE_EVENT, (event) => {
    if (typeof event.payload.percent === "number") {
      onProgress(event.payload.percent);
    }
  });
  try {
    const value = await invoke("upscale_images", {
      request: { source, style, scale, output: output ?? null },
    });
    if (!isResult(value)) {
      return null;
    }
    const preview = typeof value.preview === "string" ? value.preview : null;
    const mime = typeof value.mime === "string" && value.mime !== "" ? value.mime : "image/png";
    return {
      src: preview === null ? null : imageSrc(preview, mime),
      path: value.path,
      folder: value.folder,
      count: value.count,
      transparent: value.transparent,
    };
  } finally {
    stop();
  }
}
