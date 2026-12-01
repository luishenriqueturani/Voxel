import { describe, expect, it } from "vitest";
import { formatSource, fromName, runtimeBlock, weightLabel } from "./weightFormat";

describe("weightFormat", () => {
  it("lê a caixa e a quantização do nome", () => {
    expect(weightLabel("qwen-image-2.1-UC-Q4_K_M.gguf")).toBe("GGUF · Q4_K_M");
    expect(weightLabel("qwen-image-2.1-UC-MLX-4bit.safetensors")).toBe("Safetensors · MLX-4bit");
    expect(weightLabel("v1-5-pruned-emaonly.safetensors")).toBe("Safetensors");
    expect(weightLabel("flux-nvfp4.safetensors")).toBe("Safetensors · NVFP4");
    expect(weightLabel("pessoa-gptq.safetensors")).toBe("Safetensors · GPTQ");
    expect(fromName("merged-model").container).toBe("");
  });

  it("recusa mlx, nvfp4 e gptq pelo nome", () => {
    expect(runtimeBlock("estilo-MLX-4bit.safetensors")).toBe("requires_mlx");
    expect(runtimeBlock("peso-NVFP4.safetensors")).toBe("requires_nvfp4");
    expect(runtimeBlock("peso-AWQ.safetensors")).toBe("unsupported_quant");
    expect(runtimeBlock("qwen-Q4_K_M.gguf")).toBeNull();
  });

  it("usa a primeira parte quando o abridor é uma pasta", () => {
    expect(
      formatSource({
        opener: "weights",
        parts: [{ filename: "qwen-image-2.1-UC-Q4_K_M.gguf" }],
      }),
    ).toBe("qwen-image-2.1-UC-Q4_K_M.gguf");
    expect(
      formatSource({
        opener: "modelo.safetensors",
        parts: [{ filename: "outra.gguf" }],
      }),
    ).toBe("modelo.safetensors");
  });
});
