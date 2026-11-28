import { describe, expect, it } from "vitest";
import { defaultUpscaleDest } from "./upscale";

describe("defaultUpscaleDest", () => {
  it("coloca o sufixo ao lado do arquivo e a pasta upscale ao lado da origem", () => {
    expect(defaultUpscaleDest("/tmp/foto.png", 4, false)).toBe("/tmp/foto_4x.png");
    expect(defaultUpscaleDest("/tmp/foto.png", 8, false)).toBe("/tmp/foto_8x.png");
    expect(defaultUpscaleDest("/tmp/sprites/", 2, true)).toBe("/tmp/sprites/upscale_2x");
    expect(defaultUpscaleDest("/tmp/foto.png", 4, false, "/home/luis/Ampliar")).toBe(
      "/home/luis/Ampliar/foto_4x.png",
    );
    expect(defaultUpscaleDest("/tmp/sprites/", 2, true, "/home/luis/Ampliar/")).toBe(
      "/home/luis/Ampliar/upscale_2x",
    );
  });
});
