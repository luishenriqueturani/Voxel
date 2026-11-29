import { afterEach, describe, expect, it, vi } from "vitest";
import { inspectGeneration } from "../native/generation";
import { cfgFamilyFor, cfgFamilyOf, rememberCfgFamily } from "./cfgFamily";
import { savePreset } from "./modelPreset";

vi.mock("../native/generation", () => ({
  inspectGeneration: vi.fn(),
}));

afterEach(() => {
  rememberCfgFamily("peso.safetensors", null);
  localStorage.removeItem("voxel.modelPresets");
  vi.mocked(inspectGeneration).mockReset();
});

describe("família do CFG", () => {
  it("prefere o modelo reconhecido e cai na config de execução", () => {
    expect(cfgFamilyOf("qwen", "flux")).toBe("qwen");
    expect(cfgFamilyOf(null, "flux")).toBe("flux");
    expect(cfgFamilyOf("desconhecida", "sdxl")).toBe("sdxl");
    expect(cfgFamilyOf(null, null)).toBeNull();
  });

  it("grava a família lida do arquivo para o próximo clamp", () => {
    savePreset("peso.safetensors", {
      family: "flux",
      resolution: 1024,
      steps: 30,
      cfg: 3.5,
      backend: "vulkan",
    });
    expect(cfgFamilyFor("peso.safetensors")).toBe("flux");
    rememberCfgFamily("peso.safetensors", "qwen");
    expect(cfgFamilyFor("peso.safetensors")).toBe("qwen");
  });
});
