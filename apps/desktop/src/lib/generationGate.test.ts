import { describe, expect, it, vi } from "vitest";
import { inspectGeneration } from "../native/generation";
import { cfgFamilyFor, rememberCfgFamily } from "./cfgFamily";
import { blockIfBadConfig } from "./generationGate";
import { onPresetRequest, savePreset } from "./modelPreset";

vi.mock("../native/generation", () => ({
  inspectGeneration: vi.fn(),
}));

describe("checagem local antes de gerar", () => {
  it("reabre o preset quando o arquivo é Qwen e o preset é Flux", async () => {
    savePreset("qwen.gguf", {
      family: "flux",
      resolution: 1024,
      steps: 30,
      cfg: 4,
      backend: "rocm",
    });
    const ask = vi.fn();
    const stop = onPresetRequest(ask);
    vi.mocked(inspectGeneration).mockResolvedValue({
      family: "qwen",
      availableBackends: ["vulkan", "rocm"],
      backendMissing: false,
      advice: null,
    });
    const reportFailure = vi.fn();
    expect(await blockIfBadConfig("qwen.gguf", "rocm", reportFailure)).toBe(true);
    expect(cfgFamilyFor("qwen.gguf")).toBe("qwen");
    expect(ask).toHaveBeenCalledWith({ family: "qwen", reason: "mismatch" });
    expect(reportFailure).not.toHaveBeenCalled();
    stop();
    rememberCfgFamily("qwen.gguf", null);
    localStorage.removeItem("voxel.modelPresets");
  });

  it("recusa o ROCm sem binário", async () => {
    savePreset("sd15", {
      family: "sd15",
      resolution: 512,
      steps: 20,
      cfg: 7,
      backend: "rocm",
    });
    vi.mocked(inspectGeneration).mockResolvedValue({
      family: "sd15",
      availableBackends: ["vulkan"],
      backendMissing: true,
      advice:
        "O backend rocm foi escolhido, mas o sd-cli correspondente não está neste computador. Disponíveis: vulkan.",
    });
    const reportFailure = vi.fn();
    expect(await blockIfBadConfig("sd15", "rocm", reportFailure)).toBe(true);
    expect(reportFailure).toHaveBeenCalledOnce();
    localStorage.removeItem("voxel.modelPresets");
  });

  it("não abre o modal se a inspeção falhar", async () => {
    vi.mocked(inspectGeneration).mockRejectedValue(new Error("inspect_generation not allowed"));
    const reportFailure = vi.fn();
    expect(await blockIfBadConfig("sd15", "vulkan", reportFailure)).toBe(false);
    expect(reportFailure).not.toHaveBeenCalled();
  });

  it("deixa passar quando a família bate", async () => {
    vi.mocked(inspectGeneration).mockResolvedValue({
      family: "sd15",
      availableBackends: ["vulkan"],
      backendMissing: false,
      advice: null,
    });
    expect(await blockIfBadConfig("sd15", "vulkan", vi.fn())).toBe(false);
  });
});
