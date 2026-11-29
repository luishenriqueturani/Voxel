import { describe, expect, it } from "vitest";
import { maskFromPaint, paintDisk, paintFromMask, paintHasInk, strokePoints } from "./mask";

describe("máscara", () => {
  it("pinta um disco, apaga com a borracha e vira branco na máscara", () => {
    const pixels = new Uint8ClampedArray(8 * 8 * 4);
    paintDisk(8, 8, pixels, { x: 3, y: 3 }, 2, false);
    expect(paintHasInk(pixels)).toBe(true);
    const mask = maskFromPaint(8, 8, pixels);
    expect(mask[0]).toBe(0);
    expect(mask[3]).toBe(255);
    const center = (3 * 8 + 3) * 4;
    expect(mask[center]).toBe(255);

    paintDisk(8, 8, pixels, { x: 3, y: 3 }, 4, true);
    expect(paintHasInk(pixels)).toBe(false);
    expect(maskFromPaint(8, 8, pixels)[center]).toBe(0);
  });

  it("liga os pontos do traço para o pincel não pular", () => {
    const points = strokePoints({ x: 0, y: 0 }, { x: 10, y: 0 }, 4);
    expect(points.length).toBeGreaterThan(1);
    expect(points.at(-1)).toEqual({ x: 10, y: 0 });
    expect(strokePoints(null, { x: 1, y: 1 }, 4)).toEqual([{ x: 1, y: 1 }]);
  });

  it("devolve o overlay a partir da máscara branca", () => {
    const mask = new Uint8ClampedArray(4);
    mask[0] = 255;
    mask[1] = 255;
    mask[2] = 255;
    mask[3] = 255;
    const paint = paintFromMask(1, 1, mask);
    expect(paint[0]).toBe(255);
    expect(paint[1]).toBe(40);
    expect(paint[3]).toBe(140);
    expect(paintFromMask(1, 1, new Uint8ClampedArray(4))[3]).toBe(0);
  });
});
