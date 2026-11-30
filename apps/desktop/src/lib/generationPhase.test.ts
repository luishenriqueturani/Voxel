import { describe, expect, it } from "vitest";
import { asGenerationPhase, phasePercent } from "./generationPhase";

describe("generationPhase", () => {
  it("reconhece as quatro fases e calcula o progresso", () => {
    expect(asGenerationPhase("model")).toBe("model");
    expect(asGenerationPhase("outra")).toBeNull();
    expect(phasePercent("engine", 0, 0)).toBe(12);
    expect(phasePercent("model", 0, 0)).toBe(38);
    expect(phasePercent("prompt", 0, 0)).toBe(68);
    expect(phasePercent("sample", 5, 20)).toBe(25);
    expect(phasePercent(null, 1, 0)).toBe(0);
  });
});
