import { describe, expect, it } from "vitest";
import { preferredModelId, selectableMeshModels, selectableModels } from "./modelChoice";

describe("seletor de modelos", () => {
  it("mostra o instalado mesmo sem arquitetura e deixa malha, fundo e LoRA de fora", () => {
    const models = selectableModels(
      [
        {
          id: "sd15",
          name: "Stable Diffusion 1.5",
          installed: true,
          kind: "image",
          architecture: null,
        },
        {
          id: "peso.safetensors",
          name: "peso.safetensors",
          installed: true,
          kind: "unknown",
          architecture: "unknown",
        },
        {
          id: "ausente.safetensors",
          name: "ausente.safetensors",
          installed: false,
          kind: "unknown",
          architecture: null,
        },
        {
          id: "triposr",
          name: "TripoSR",
          installed: true,
          kind: "mesh",
          architecture: null,
        },
        {
          id: "u2net",
          name: "U²-Net",
          installed: true,
          kind: "background",
          architecture: null,
        },
        {
          id: "realesrgan-x4plus",
          name: "Real-ESRGAN Foto 4×",
          installed: true,
          kind: "upscale",
          architecture: null,
        },
        {
          id: "Kafka_honkai_flux.safetensors",
          name: "Kafka_honkai_flux.safetensors",
          installed: true,
          kind: "lora",
          architecture: "flux",
        },
      ],
      "arquitetura desconhecida",
    );
    expect(models).toEqual([
      { id: "sd15", name: "Stable Diffusion 1.5" },
      { id: "peso.safetensors", name: "peso.safetensors · arquitetura desconhecida" },
    ]);
  });

  it("lista só as malhas instaladas", () => {
    expect(
      selectableMeshModels([
        {
          id: "sd15",
          name: "Stable Diffusion 1.5",
          installed: true,
          kind: "image",
          architecture: null,
        },
        {
          id: "triposr",
          name: "TripoSR",
          installed: true,
          kind: "mesh",
          architecture: null,
        },
        {
          id: "sf3d",
          name: "SF3D",
          installed: false,
          kind: "mesh",
          architecture: null,
        },
      ]),
    ).toEqual([{ id: "triposr", name: "TripoSR" }]);
  });

  it("mantém o modelo se ele ainda está na lista", () => {
    expect(preferredModelId("triposr", [{ id: "sf3d" }, { id: "triposr" }])).toBe("triposr");
    expect(preferredModelId("sd15", [{ id: "triposr" }])).toBe("triposr");
    expect(preferredModelId("sd15", [])).toBe("sd15");
  });
});
