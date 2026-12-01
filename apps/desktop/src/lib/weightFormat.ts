const QUANTS: ReadonlyArray<readonly [string, string]> = [
  ["mlx-8bit", "MLX-8bit"],
  ["mlx-6bit", "MLX-6bit"],
  ["mlx-4bit", "MLX-4bit"],
  ["mlx_8bit", "MLX-8bit"],
  ["mlx_6bit", "MLX-6bit"],
  ["mlx_4bit", "MLX-4bit"],
  ["nvfp4", "NVFP4"],
  ["gptq", "GPTQ"],
  ["awq", "AWQ"],
  ["q8_0", "Q8_0"],
  ["q6_k", "Q6_K"],
  ["q5_k_m", "Q5_K_M"],
  ["q5_k_s", "Q5_K_S"],
  ["q4_k_m", "Q4_K_M"],
  ["q4_k_s", "Q4_K_S"],
  ["q4_k_l", "Q4_K_L"],
  ["q3_k_m", "Q3_K_M"],
  ["q4_0", "Q4_0"],
  ["q4_1", "Q4_1"],
  ["q5_0", "Q5_0"],
  ["q5_1", "Q5_1"],
  ["bf16", "BF16"],
  ["fp16", "FP16"],
  ["fp8", "FP8"],
  ["int8", "INT8"],
  ["f16", "FP16"],
  ["f32", "FP32"],
  ["mlx", "MLX"],
  ["q8", "Q8"],
  ["q6", "Q6"],
  ["q5", "Q5"],
  ["q4", "Q4"],
];

export type WeightFormat = {
  container: string;
  quant: string;
};

export type RuntimeBlock = "requires_mlx" | "requires_nvfp4" | "unsupported_quant";

/** Lê `.safetensors` / `.gguf` e siglas de quantização no nome. */
export function fromName(name: string): WeightFormat {
  const lower = name.toLowerCase();
  let container = "";
  if (lower.includes(".gguf")) {
    container = "gguf";
  } else if (lower.includes(".safetensors")) {
    container = "safetensors";
  }
  return { container, quant: quantOf(lower) };
}

/** Texto para a interface: `GGUF · Q4_K_M`. */
export function weightLabel(name: string): string {
  const format = fromName(name);
  const box = containerLabel(format.container);
  if (box === "" && format.quant === "") {
    return "";
  }
  if (format.quant === "") {
    return box;
  }
  if (box === "") {
    return format.quant;
  }
  return `${box} · ${format.quant}`;
}

/** Motivo de recusa lido do nome, para MLX / NVFP4 / GPTQ / AWQ. */
export function runtimeBlock(name: string): RuntimeBlock | null {
  const quant = fromName(name).quant.toLowerCase();
  if (quant.startsWith("mlx")) {
    return "requires_mlx";
  }
  if (quant === "nvfp4") {
    return "requires_nvfp4";
  }
  if (quant === "gptq" || quant === "awq") {
    return "unsupported_quant";
  }
  return null;
}

/** Nome do arquivo no Hub: o abridor, ou a primeira parte se for pasta. */
export function formatSource(pkg: { opener: string; parts: { filename: string }[] }): string {
  if (pkg.opener.includes(".")) {
    return pkg.opener;
  }
  return pkg.parts[0]?.filename ?? pkg.opener;
}

function containerLabel(container: string): string {
  if (container === "gguf") {
    return "GGUF";
  }
  if (container === "safetensors") {
    return "Safetensors";
  }
  return "";
}

function quantOf(lower: string): string {
  const found = QUANTS.find(([needle]) => lower.includes(needle));
  return found?.[1] ?? "";
}
