import { describe, expect, it } from "vitest";
import {
  addLora,
  clampLoraStrength,
  familyOf,
  inheritLoras,
  isLoraFile,
  normalizeLoras,
  selectableLoras,
} from "./lora";

describe("LoRA de estilo", () => {
  it("marca como incompatível o LoRA de outra família", () => {
    const library = [
      { id: "qwen", name: "Qwen", kind: "image", family: "qwen", installed: true },
      { id: "anime", name: "Anime", kind: "lora", family: "qwen", installed: true },
      { id: "kafka", name: "Kafka", kind: "lora", family: "flux", installed: true },
      { id: "solto", name: "Solto", kind: "lora", family: null, installed: true },
    ];
    expect(familyOf(library, "qwen")).toBe("qwen");
    expect(familyOf(library, "ausente")).toBeNull();
    expect(selectableLoras(library, "qwen")).toEqual([
      { id: "anime", name: "Anime", compatible: true },
      { id: "kafka", name: "Kafka", compatible: false },
      { id: "solto", name: "Solto", compatible: true },
    ]);
    expect(selectableLoras(library).every((option) => option.compatible)).toBe(true);
  });

  it("reconhece o arquivo e limita a força", () => {
    expect(
      isLoraFile({ id: "omni-lora-v0.1", name: "Omni", filename: "omni-lora.safetensors" }),
    ).toBe(true);
    expect(
      isLoraFile({ id: "sd15", name: "SD 1.5", filename: "v1-5.safetensors", kind: "image" }),
    ).toBe(false);
    expect(isLoraFile({ id: "Kafka_honkai_flux.safetensors", name: "Kafka", kind: "lora" })).toBe(
      true,
    );
    expect(
      isLoraFile({ id: "moss-uncensored-lora/merged-model", name: "Moss", kind: "image" }),
    ).toBe(false);
    expect(clampLoraStrength(0.83)).toBe(0.85);
    expect(clampLoraStrength(9)).toBe(2);
    expect(clampLoraStrength(Number.NaN)).toBe(1);
  });

  it("lista só os instalados e herda os do fluxo", () => {
    expect(
      selectableLoras([
        { id: "omni", name: "Omni", filename: "omni-lora.safetensors", installed: true },
        { id: "sd15", name: "SD 1.5", filename: "v1-5.safetensors", installed: true },
        { id: "outro", name: "Outro LoRA", kind: "lora", installed: false },
      ]),
    ).toEqual([{ id: "omni", name: "Omni", compatible: true }]);
    expect(inheritLoras(undefined, [{ id: "omni", strength: 0.8 }])).toEqual([
      { id: "omni", strength: 0.8 },
    ]);
    expect(inheritLoras([], [{ id: "omni", strength: 0.8 }])).toEqual([]);
    expect(
      normalizeLoras([
        { id: "a", strength: 1 },
        { id: "a", strength: 0.5 },
      ]),
    ).toEqual([{ id: "a", strength: 1 }]);
    expect(addLora([], "estilo")).toEqual([{ id: "estilo", strength: 1 }]);
  });
});
