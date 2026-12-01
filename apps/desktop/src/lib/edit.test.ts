import { describe, expect, it } from "vitest";
import { blankEdit, canStartEdit, generationRequest } from "./edit";

const params = { width: 512, height: 512, steps: 20, cfg: 7, count: 1 };

describe("generationRequest", () => {
  it("manda a imagem e a intensidade ao variar, e a máscara só ao pintar", () => {
    const vary = generationRequest("gato", "", "sd15", params, 3, {
      mode: "vary",
      strength: 0.4,
      sourcePath: "/origem.png",
      maskPng: "data:image/png",
      instruction: "de chapéu",
    });
    expect(vary).toMatchObject({
      prompt: "(de chapéu:1.6) BREAK [gato]",
      mode: "vary",
      strength: 0.4,
      sourcePath: "/origem.png",
      maskPng: null,
      negativePrompt: null,
    });

    const paint = generationRequest("gato", "texto", "sd15", params, 3, {
      mode: "inpaint",
      strength: 0.8,
      sourcePath: "/origem.png",
      maskPng: "data:image/png",
      instruction: "",
    });
    expect(paint.maskPng).toBe("data:image/png");
    expect(paint.negativePrompt).toBe("texto");

    const marked = generationRequest("cena (noite)", "", "sd15", params, null, {
      mode: "inpaint",
      strength: 0.75,
      sourcePath: "/origem.png",
      maskPng: "data:image/png",
      instruction: "gato (preto)",
    });
    expect(marked.prompt).toBe("(gato \\(preto\\):1.6) BREAK [cena \\(noite\\)]");

    const tile = generationRequest("tecido", "", "sd15", params, null, {
      mode: "tile",
      strength: 0.75,
      sourcePath: "/origem.png",
      maskPng: "data:image/png",
      instruction: "sem emenda",
    });
    expect(tile).toMatchObject({
      prompt: "tecido",
      mode: "tile",
      sourcePath: null,
      maskPng: null,
      seed: null,
    });

    const reference = generationRequest("gato", "", "sd15", params, 3, {
      mode: "new",
      strength: 0.35,
      sourcePath: "/aberta.png",
      referencePath: "/tmp/foto.png",
      maskPng: null,
      instruction: "não usar",
    });
    expect(reference).toMatchObject({
      prompt: "gato",
      mode: "vary",
      strength: 0.35,
      sourcePath: "/tmp/foto.png",
      maskPng: null,
    });

    const upscale = generationRequest("gato", "", "sd15", params, 3, {
      mode: "upscale",
      strength: 0.75,
      sourcePath: "/origem.png",
      maskPng: null,
      instruction: "",
      upscaleStyle: "photo",
      upscaleScale: 4,
      upscaleFolder: null,
    });
    expect(upscale).toMatchObject({ mode: "new", sourcePath: null });

    const qwen = generationRequest("gato", "", "qwen", params, 3, blankEdit, undefined, "qwen");
    expect(qwen.cfg).toBe(4);
    const styled = generationRequest(
      "gato",
      "",
      "sd15",
      params,
      3,
      blankEdit,
      undefined,
      undefined,
      [{ id: "estilo", strength: 0.8 }],
    );
    expect(styled.loras).toEqual([{ id: "estilo", strength: 0.8 }]);
    expect(
      canStartEdit({
        mode: "upscale",
        strength: 0.75,
        sourcePath: "/origem.png",
        maskPng: null,
        instruction: "",
        upscaleStyle: "photo",
        upscaleScale: 4,
        upscaleFolder: null,
      }),
    ).toBe(true);
    expect(
      canStartEdit({
        mode: "upscale",
        strength: 0.75,
        sourcePath: null,
        maskPng: null,
        instruction: "",
        upscaleStyle: "anime",
        upscaleScale: 2,
        upscaleFolder: "/tmp/sprites",
      }),
    ).toBe(true);
    expect(
      canStartEdit({
        mode: "upscale",
        strength: 0.75,
        sourcePath: null,
        maskPng: null,
        instruction: "",
        upscaleStyle: "photo",
        upscaleScale: 4,
        upscaleFolder: null,
      }),
    ).toBe(false);
  });
});
