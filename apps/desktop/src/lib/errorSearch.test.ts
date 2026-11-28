import { describe, expect, it } from "vitest";
import { adviceFromLog, queryFromLog, searchUrl } from "./errorSearch";

const crash = `Classificação: native-crash
Backend: rocm
  configuração: ok
  consulta: rocm cachyos RX 7600 gfx1102 SIGSEGV libamdhip64
--- stderr ---
ggml_cuda_init
`;

const mismatch = `Mensagem: Este arquivo é Qwen Image.
  configuração: Este arquivo é Qwen Image. O preset está como Flux.
`;

describe("parecer e consulta no log", () => {
  it("lê a configuração ok e monta a URL sem o prompt", () => {
    expect(adviceFromLog(crash)).toBe("ok");
    expect(queryFromLog(crash)).toBe("rocm cachyos RX 7600 gfx1102 SIGSEGV libamdhip64");
    expect(searchUrl("rocm SIGSEGV")).toBe("https://duckduckgo.com/?q=rocm%20SIGSEGV");
  });

  it("esconde a busca quando a família diverge", () => {
    expect(adviceFromLog(mismatch)?.includes("Qwen Image")).toBe(true);
    expect(queryFromLog(mismatch)).toBeNull();
  });

  it("monta a consulta pelo sinal se o log não tiver o campo", () => {
    expect(
      queryFromLog("Classificação: native-crash\nBackend: rocm\nsinal: 11 (SIGSEGV)\nlibamdhip64"),
    ).toBe("rocm SIGSEGV libamdhip64");
  });

  it("não pesquisa falha de comando do Tauri", () => {
    expect(queryFromLog("inspect_generation not allowed. Command not found")).toBeNull();
  });
});
