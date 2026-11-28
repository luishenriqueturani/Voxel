export function adviceFromLog(log: string): string | null {
  const value = field(log, "configuração");
  if (value === null || value === "ok") {
    return value === "ok" ? "ok" : null;
  }
  return value;
}

export function queryFromLog(log: string): string | null {
  const value = field(log, "consulta");
  if (value !== null && value !== "" && value !== "—") {
    return value;
  }
  return fallbackQuery(log);
}

function fallbackQuery(log: string): string | null {
  if (/command not found|not allowed/i.test(log)) {
    return null;
  }
  const tokens: string[] = [];
  const backend = field(log, "backend");
  if (backend !== null && backend !== "") {
    tokens.push(backend);
  }
  if (/SIGSEGV|sinal:\s*11/i.test(log)) {
    tokens.push("SIGSEGV");
  } else if (/SIGABRT|sinal:\s*6/i.test(log)) {
    tokens.push("SIGABRT");
  }
  if (/libamdhip64/i.test(log)) {
    tokens.push("libamdhip64");
  }
  if (/native-crash|ROCm|HIP/i.test(log) && !tokens.includes("rocm")) {
    tokens.push("ROCm");
  }
  return tokens.length > 0 ? tokens.join(" ") : null;
}

export function searchUrl(query: string): string {
  return `https://duckduckgo.com/?q=${encodeURIComponent(query)}`;
}

function field(log: string, name: string): string | null {
  const prefix = `${name}:`;
  for (const line of log.split("\n")) {
    const trimmed = line.trim();
    if (trimmed.toLocaleLowerCase().startsWith(prefix)) {
      return trimmed.slice(prefix.length).trim();
    }
  }
  return null;
}
