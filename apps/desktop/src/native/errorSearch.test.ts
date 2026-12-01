import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { requestErrorOpinion, searchError } from "./errorSearch";

vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => true,
  invoke: vi.fn(),
}));

describe("busca de erro no Voxel", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  it("entrega as fontes quando o core responde", async () => {
    vi.mocked(invoke).mockResolvedValue({
      hits: [{ title: "MIOpen", source: "github.com", url: "https://github.com/ROCm/MIOpen" }],
      canOpinion: false,
    });
    await expect(searchError("rocm SIGSEGV")).resolves.toEqual({
      hits: [{ title: "MIOpen", source: "github.com", url: "https://github.com/ROCm/MIOpen" }],
      canOpinion: false,
    });
    expect(invoke).toHaveBeenCalledWith("search_error", { query: "rocm SIGSEGV" });
  });

  it("ignora payload estranho", async () => {
    vi.mocked(invoke).mockResolvedValue({ hits: "não" });
    await expect(searchError("rocm")).resolves.toBeNull();
  });

  it("pede o parecer com o log e as fontes", async () => {
    const hits = [{ title: "MIOpen", source: "github.com", url: "https://github.com/ROCm/MIOpen" }];
    vi.mocked(invoke).mockResolvedValue({
      causa: "ISA",
      driver: "HIP",
      acao: "Vulkan",
      confianca: "alta",
    });
    await expect(requestErrorOpinion("Classificação: native-crash", hits)).resolves.toMatchObject({
      causa: "ISA",
      acao: "Vulkan",
    });
    expect(invoke).toHaveBeenCalledWith("error_opinion", {
      log: "Classificação: native-crash",
      hits,
    });
  });
});
