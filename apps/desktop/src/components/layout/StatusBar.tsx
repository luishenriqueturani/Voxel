import { isTauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useDownloadQueue } from "../../downloads/DownloadProvider";
import { useQueueJob } from "../../hooks/useQueueJob";
import { asGenerationPhase } from "../../lib/generationPhase";
import { environmentLabel } from "../../lib/pythonStatus";
import { listenToGenerationProgress } from "../../native/generation";
import type { PythonProgress } from "../../native/pythonEnv";
import { queueCounts, queueJobFinished } from "../../native/queue";
import type { MachineStatus } from "../../native/status";

type StatusBarProps = {
  status: MachineStatus | null;
  environment?: PythonProgress;
  generating?: boolean;
  generationPhase?: string | null;
  generationStep?: number;
  generationTotal?: number;
  onOpenSettings: () => void;
  onOpenQueue: () => void;
};

type LiveGeneration = {
  phase: string | null;
  step: number;
  total: number;
};

function imageBackendName(
  backend: string | null | undefined,
  t: (key: string) => string,
  unknown: string,
): string {
  if (backend === "vulkan" || backend === "rocm" || backend === "cuda" || backend === "cpu") {
    return t(`setup.backends.${backend}`);
  }
  return backend && backend !== "" ? backend : unknown;
}

function gib(bytes: number): string {
  return (bytes / 1024 ** 3).toFixed(1);
}

function generationLabel(
  phase: string | null | undefined,
  step: number,
  total: number,
  t: (key: string, values?: Record<string, unknown>) => string,
): string {
  const named = asGenerationPhase(phase) ?? (total > 0 ? "sample" : "engine");
  const label = t(`generation.phases.${named}`);
  if (named === "sample" && total > 0) {
    return t("status.generationStep", { label, step, total });
  }
  return t("status.generation", { label });
}

export function StatusBar({
  status,
  environment,
  generating = false,
  generationPhase = null,
  generationStep = 0,
  generationTotal = 0,
  onOpenSettings,
  onOpenQueue,
}: StatusBarProps) {
  const { t } = useTranslation();
  const downloads = useDownloadQueue();
  const { job } = useQueueJob();
  const counts = queueCounts(job);
  const unknown = t("status.unknown");
  const queueBusy =
    job !== null &&
    !queueJobFinished(job) &&
    job.items.some((item) => item.status === "images" || item.status === "mesh");
  const [live, setLive] = useState<LiveGeneration | null>(null);
  const watching = generating || queueBusy;
  useEffect(() => {
    if (!watching) {
      setLive(null);
      return;
    }
    let stop: () => void = () => undefined;
    let cancelled = false;
    void listenToGenerationProgress((progress) => {
      setLive({
        phase: progress.phase ?? null,
        step: progress.step,
        total: progress.total,
      });
    }).then((unlisten) => {
      if (cancelled) {
        unlisten();
        return;
      }
      stop = unlisten;
    });
    return () => {
      cancelled = true;
      stop();
    };
  }, [watching]);
  const shown = generating
    ? { phase: generationPhase, step: generationStep, total: generationTotal }
    : queueBusy
      ? live
      : null;
  const queueLabel =
    job === null ? unknown : t(counts.paused ? "queue.progressPaused" : "queue.progress", counts);
  const download = downloadLabel(downloads, t);
  const memory = (used: number | null, total: number | null) =>
    used === null || total === null
      ? unknown
      : t("status.gib", { used: gib(used), total: gib(total) });
  const gpu = status?.gpuName ? status.gpuName : unknown;
  const backend = imageBackendName(status?.backend, t, unknown);

  return (
    <footer className="relative z-10 flex min-h-8 shrink-0 flex-wrap items-center gap-x-4 gap-y-1 border-t border-zinc-200 bg-zinc-50 px-3 py-1 text-xs text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-400">
      <span>
        {t("status.gpu")}: {gpu}
      </span>
      <span>
        {t("status.imageBackend")}: {backend}
      </span>
      {shown === null ? null : (
        <span aria-live="polite">{generationLabel(shown.phase, shown.step, shown.total, t)}</span>
      )}
      <span>
        {t("status.vram")}: {memory(status?.vramUsedBytes ?? null, status?.vramTotalBytes ?? null)}
      </span>
      <span>
        {t("status.gpuUse")}:{" "}
        {status?.gpuPercent === null || status?.gpuPercent === undefined
          ? unknown
          : t("status.percent", { value: status.gpuPercent })}
      </span>
      <span>
        {t("status.cpu")}:{" "}
        {status?.cpuPercent === null || status?.cpuPercent === undefined
          ? unknown
          : t("status.percent", { value: status.cpuPercent })}
      </span>
      <span>
        {t("status.ram")}: {memory(status?.ramUsedBytes ?? null, status?.ramTotalBytes ?? null)}
      </span>
      <span>
        {t("status.cpuTemp")}:{" "}
        {status?.cpuCelsius === null || status?.cpuCelsius === undefined
          ? unknown
          : t("status.celsius", { value: status.cpuCelsius })}
      </span>
      <span>
        {t("status.gpuTemp")}:{" "}
        {status?.gpuCelsius === null || status?.gpuCelsius === undefined
          ? unknown
          : t("status.celsius", { value: status.gpuCelsius })}
      </span>
      <button type="button" onClick={onOpenQueue} className="underline-offset-2 hover:underline">
        {t("status.queue")}: {queueLabel}
      </button>
      <span>
        {t("status.environment")}: {environmentLabel(environment, t)}
      </span>
      {download === null && isTauri() ? null : (
        <div className="ml-auto flex min-w-0 items-center gap-3">
          {download === null ? null : (
            <span className="truncate" title={download} aria-live="polite">
              {download}
            </span>
          )}
          {isTauri() ? null : (
            <button
              type="button"
              onClick={onOpenSettings}
              className="underline-offset-2 hover:underline"
            >
              {t("status.preferences")}
            </button>
          )}
        </div>
      )}
    </footer>
  );
}

function downloadLabel(
  downloads: ReturnType<typeof useDownloadQueue>,
  t: (key: string, values?: Record<string, unknown>) => string,
): string | null {
  const active = downloads.active;
  if (active === null) {
    return null;
  }
  const progress = downloads.progress;
  const verifying =
    progress?.phase === "verify" ||
    (progress !== null && progress.total > 0 && progress.received >= progress.total);
  const percent =
    progress !== null && progress.total > 0
      ? ` ${Math.min(100, Math.round((progress.received / progress.total) * 100))}%`
      : "";
  const waiting =
    downloads.waiting.length > 0
      ? ` · ${t("status.downloadWaiting", { count: downloads.waiting.length })}`
      : "";
  const name = verifying
    ? t("status.downloadVerify", { name: active.label })
    : t("status.download", { name: active.label });
  return `${name}${percent}${waiting}`;
}
