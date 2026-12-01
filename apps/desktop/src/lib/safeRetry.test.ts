import { describe, expect, it } from "vitest";
import type { GenerationParams } from "./promptParams";
import {
  actionOf,
  applySafeRetry,
  canSafeRetry,
  lightenParams,
  nextImageBackend,
} from "./safeRetry";

const params: GenerationParams = {
  resolution: 1024,
  aspect: "16:9",
  width: 1024,
  height: 576,
  steps: 25,
  cfg: 7,
  seed: "3",
  count: 1,
};

describe("retry seguro", () => {
  it("reconhece as ações do modal", () => {
    expect(canSafeRetry("retry-lighter")).toBe(true);
    expect(canSafeRetry("resume-download")).toBe(false);
    expect(actionOf({ summaryKey: "error.summary.outOfMemory", log: "" })).toBe("retry-lighter");
    expect(
      actionOf({
        action: "retry-without-miopen",
        summaryKey: "error.summary.unknown",
        log: "",
      }),
    ).toBe("retry-without-miopen");
  });

  it("alivia a resolução e troca o backend", () => {
    expect(nextImageBackend("rocm")).toBe("vulkan");
    expect(nextImageBackend("vulkan")).toBe("cpu");
    expect(nextImageBackend("cpu")).toBeNull();
    expect(lightenParams(params)).toMatchObject({ resolution: 768, width: 768, height: 448 });
    expect(lightenParams({ ...params, resolution: 256, width: 256, height: 256 })).toBeNull();
  });

  it("monta o fallback da classificação", () => {
    expect(
      applySafeRetry("retry-lighter", { backend: "vulkan", params, outputMode: "2d" }).params,
    ).toMatchObject({ resolution: 768, width: 768, height: 448 });
    expect(
      applySafeRetry("restart-with-fallback", { backend: "rocm", params, outputMode: "2d" }),
    ).toEqual({ backend: "vulkan" });
    expect(
      applySafeRetry("retry-without-miopen", { backend: "vulkan", params, outputMode: "3d" }),
    ).toEqual({ pythonSafe: true });
  });
});
