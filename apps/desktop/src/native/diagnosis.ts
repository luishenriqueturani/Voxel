import { invoke, isTauri } from "@tauri-apps/api/core";

export type DiagnosticLog = {
  name: string;
  path: string;
  kind: string;
  tags?: string[];
  bytes: number;
};

export type DiagnosticSnapshot = {
  report: string;
  logs: DiagnosticLog[];
  logsDir: string;
  debugDir: string;
};

function isLog(value: unknown): value is DiagnosticLog {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const file = value as DiagnosticLog;
  return (
    typeof file.name === "string" &&
    typeof file.path === "string" &&
    typeof file.kind === "string" &&
    typeof file.bytes === "number" &&
    (file.tags === undefined ||
      (Array.isArray(file.tags) && file.tags.every((tag) => typeof tag === "string")))
  );
}

function isSnapshot(value: unknown): value is DiagnosticSnapshot {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const snap = value as DiagnosticSnapshot;
  return (
    typeof snap.report === "string" &&
    Array.isArray(snap.logs) &&
    snap.logs.every(isLog) &&
    typeof snap.logsDir === "string" &&
    typeof snap.debugDir === "string"
  );
}

export async function loadDiagnosticSnapshot(): Promise<DiagnosticSnapshot | null> {
  if (!isTauri()) {
    return null;
  }
  const value = await invoke("diagnostic_snapshot");
  return isSnapshot(value) ? value : null;
}
