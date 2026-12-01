import { frameSize, type GenerationParams, type OutputMode } from "./promptParams";

export const SAFE_RETRY_ACTIONS = [
  "retry-without-miopen",
  "retry-lighter",
  "restart-with-fallback",
] as const;

export type SafeRetryAction = (typeof SAFE_RETRY_ACTIONS)[number];

export type SafeRetry = {
  backend?: string;
  params?: GenerationParams;
  pythonSafe?: boolean;
};

export function canSafeRetry(action: string | undefined): action is SafeRetryAction {
  return SAFE_RETRY_ACTIONS.some((item) => item === action);
}

export function actionOf(notice: { action?: string; summaryKey: string; log: string }): string {
  if (notice.action !== undefined && notice.action !== "" && notice.action !== "none") {
    return notice.action;
  }
  if (notice.summaryKey.includes("incompatibleKernel")) {
    return "retry-without-miopen";
  }
  if (notice.summaryKey.includes("outOfMemory")) {
    return "retry-lighter";
  }
  if (notice.summaryKey.includes("nativeCrash")) {
    return "restart-with-fallback";
  }
  const line = notice.log.split("\n").find((row) => row.startsWith("Ação: "));
  return line?.slice("Ação: ".length).trim() ?? "none";
}

export function nextImageBackend(current: string): string | null {
  if (current === "rocm" || current === "cuda") {
    return "vulkan";
  }
  if (current === "vulkan") {
    return "cpu";
  }
  return null;
}

export function lightenParams(params: GenerationParams): GenerationParams | null {
  const current = Math.max(params.resolution, params.width, params.height);
  const resolution = lightenResolution(current);
  if (resolution === undefined) {
    return null;
  }
  return { ...params, resolution, ...frameSize(resolution, params.aspect) };
}

export function applySafeRetry(
  action: string,
  input: { backend: string; params: GenerationParams; outputMode: OutputMode },
): SafeRetry {
  if (action === "retry-lighter") {
    const params = lightenParams(input.params);
    return params === null ? {} : { params };
  }
  if (action === "retry-without-miopen" && input.outputMode === "3d") {
    return { pythonSafe: true };
  }
  if (action === "restart-with-fallback" || action === "retry-without-miopen") {
    const backend = nextImageBackend(input.backend);
    return backend === null ? {} : { backend };
  }
  return {};
}

function lightenResolution(resolution: number): number | undefined {
  if (resolution >= 1024) {
    return 768;
  }
  if (resolution >= 768) {
    return 512;
  }
  if (resolution > 256) {
    return 256;
  }
  return undefined;
}
