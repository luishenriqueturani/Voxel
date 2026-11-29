import { describe, expect, it } from "vitest";
import { cfgRange, clampCfg, maskCfgInput } from "./cfgRange";

describe("cfgRange", () => {
  it("limita o CFG à faixa da família", () => {
    expect(cfgRange("sd15")).toEqual({ min: 5, max: 12, step: 0.5 });
    expect(cfgRange("sdxl")).toEqual({ min: 4, max: 8, step: 0.5 });
    expect(cfgRange("flux")).toEqual({ min: 1, max: 4, step: 0.5 });
    expect(cfgRange("qwen")).toEqual({ min: 1, max: 4, step: 0.5 });
    expect(cfgRange(undefined)).toEqual({ min: 0, max: 30, step: 0.5 });
    expect(clampCfg("qwen", 700)).toBe(4);
    expect(clampCfg("sd15", 1)).toBe(5);
    expect(clampCfg("flux", 3.7)).toBe(3.5);
    expect(clampCfg("sdxl", Number.NaN)).toBe(4);
  });

  it("não deixa o rascunho passar do máximo enquanto se digita", () => {
    expect(maskCfgInput("700", "sd15")).toEqual({ draft: "12", commit: 12 });
    expect(maskCfgInput("3.", "qwen")).toEqual({ draft: "3.", commit: null });
    expect(maskCfgInput("1", "sd15")).toEqual({ draft: "1", commit: null });
    expect(maskCfgInput("7", "sd15")).toEqual({ draft: "7", commit: 7 });
    expect(maskCfgInput("3.5", "qwen")).toEqual({ draft: "3.5", commit: 3.5 });
  });
});
