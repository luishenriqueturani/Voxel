import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { openLocalPath } from "../../native/files";
import { imageSrc, listenToGenerationProgress } from "../../native/generation";
import {
  imageFolder,
  loadQueuePreview,
  loadQueueThumbnails,
  previewQueueItem,
  type QueueItem,
  type QueueJob,
  queueCounts,
} from "../../native/queue";
import { ImageStage } from "./ImageStage";
import { WorkCard } from "./WorkCard";

type QueueLivePreviewProps = {
  job: QueueJob | null;
  queued?: boolean;
  held?: boolean;
};

const STATUSES = ["pending", "images", "mesh", "done", "failed", "cancelled"] as const;

function rowProgress(
  entry: QueueItem,
  runningId: string | undefined,
  liveIndex: number,
  liveCount: number,
): { status: string; done: number } {
  if (entry.id !== runningId || liveCount === 0) {
    return { status: entry.status, done: entry.images };
  }
  return {
    status: entry.status === "pending" ? "images" : entry.status,
    done: Math.min(entry.count, Math.max(entry.images, liveIndex + 1)),
  };
}

function statusKey(status: string): (typeof STATUSES)[number] {
  return STATUSES.find((item) => item === status) ?? "pending";
}

export function QueueLivePreview({ job, queued = false, held = false }: QueueLivePreviewProps) {
  const { t } = useTranslation();
  const [pickedId, setPickedId] = useState<string | null>(null);
  const [shownPath, setShownPath] = useState<string | null>(null);
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [previewSrc, setPreviewSrc] = useState<string | null>(null);
  const [liveSrc, setLiveSrc] = useState<string | null>(null);
  const [liveStep, setLiveStep] = useState(0);
  const [liveTotal, setLiveTotal] = useState(0);
  const [liveIndex, setLiveIndex] = useState(0);
  const [liveCount, setLiveCount] = useState(0);
  const [livePhase, setLivePhase] = useState<string | null>(null);
  const item = job === null ? null : previewQueueItem(job, pickedId);
  const paths = item?.imagePaths ?? [];
  const itemBusy =
    job?.items.some((entry) => entry.status === "images" || entry.status === "mesh") === true;
  const generating = job?.status === "running" || itemBusy;
  const [chosen, setChosen] = useState(false);
  const previews = useRef(new Map<string, string>());
  const thumbSrc = shownPath === null ? "" : (thumbs[shownPath] ?? "");
  const showLive = generating && liveSrc !== null && !chosen;
  const src = showLive ? liveSrc : (previewSrc ?? thumbSrc);
  const runningId =
    job?.items.find((entry) => entry.status === "images" || entry.status === "mesh")?.id ??
    (generating ? job?.items.find((entry) => entry.status === "pending")?.id : undefined);
  const counts = queueCounts(job);
  const pathKey = paths.join("|");
  const phase = livePhase ?? (liveTotal > 0 ? null : "engine");
  const jobId = job?.id ?? null;
  const itemId = item?.id ?? null;

  useEffect(() => {
    if (itemId !== null) {
      setChosen(false);
    }
  }, [itemId]);

  useEffect(() => {
    const current = pathKey === "" ? [] : pathKey.split("|");
    setShownPath((shown) =>
      shown !== null && current.includes(shown) ? shown : (current[0] ?? null),
    );
  }, [pathKey]);

  useEffect(() => {
    const kept = new Set(pathKey.split("|"));
    for (const path of previews.current.keys()) {
      if (!kept.has(path)) {
        previews.current.delete(path);
      }
    }
    if (pathKey === "") {
      setThumbs((current) => (Object.keys(current).length === 0 ? current : {}));
      return;
    }
    const current = pathKey.split("|");
    let cancelled = false;
    void loadQueueThumbnails(current).then((next) => {
      if (!cancelled) {
        setThumbs(next);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [pathKey]);

  useEffect(() => {
    const cached = shownPath === null ? undefined : previews.current.get(shownPath);
    setPreviewSrc(cached ?? null);
    if (shownPath === null || showLive || cached !== undefined) {
      return;
    }
    let cancelled = false;
    void loadQueuePreview(shownPath).then((next) => {
      if (next !== null) {
        previews.current.set(shownPath, next);
      }
      if (!cancelled) {
        setPreviewSrc(next);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [showLive, shownPath]);

  useEffect(() => {
    setLiveSrc(null);
    setLiveStep(0);
    setLiveTotal(0);
    setLiveIndex(0);
    setLiveCount(0);
    setLivePhase(null);
    if (jobId === null) {
      return;
    }
  }, [jobId]);

  useEffect(() => {
    let stop = () => {};
    void listenToGenerationProgress((event) => {
      setLiveSrc((current) => (event.preview ? imageSrc(event.preview) : current));
      setLiveStep(event.step);
      setLiveTotal(event.total);
      setLiveIndex(event.index ?? 0);
      setLiveCount(event.count ?? 0);
      setLivePhase(event.phase ?? null);
    }).then((unlisten) => {
      stop = unlisten;
    });
    return () => {
      stop();
    };
  }, []);

  async function pickItem(next: QueueItem) {
    setPickedId(next.id);
    const first = next.imagePaths?.[0];
    if (next.status !== "done" || first === undefined) {
      return;
    }
    await openLocalPath(imageFolder(first));
  }

  return (
    <aside
      aria-label={t("flows.preview")}
      className="flex min-h-0 min-w-[24rem] flex-[1.1] flex-col gap-3 border-l border-zinc-200 p-4 dark:border-zinc-800"
    >
      <h2 className="text-sm font-medium">{t("flows.preview")}</h2>
      {job === null ? (
        <p className="text-sm text-zinc-500">
          {queued ? t(held ? "flows.held" : "flows.queued") : t("flows.previewEmpty")}
        </p>
      ) : (
        <>
          <p className="text-sm">
            {t(counts.paused ? "queue.progressPaused" : "queue.progress", counts)}
          </p>
          {src === "" && !generating ? (
            <p className="text-sm text-zinc-500">{t("flows.previewNone")}</p>
          ) : (
            <div className="relative min-h-0 flex-1">
              {src === "" ? (
                <WorkCard
                  step={liveStep}
                  total={liveTotal}
                  image={liveIndex}
                  images={liveCount}
                  phase={phase}
                />
              ) : (
                <ImageStage src={src} alt={t("generation.preview")} hint>
                  {generating ? (
                    <WorkCard
                      step={liveStep}
                      total={liveTotal}
                      image={liveIndex}
                      images={liveCount}
                      phase={phase}
                    />
                  ) : null}
                </ImageStage>
              )}
            </div>
          )}
          {paths.length > 1 ? (
            <div className="flex flex-wrap gap-2">
              {paths.map((path, index) => (
                <button
                  key={path}
                  type="button"
                  aria-pressed={path === shownPath}
                  aria-label={t("flows.previewImage", { index: index + 1 })}
                  className="h-16 w-16 overflow-hidden rounded-md border border-zinc-300 aria-pressed:ring-2 aria-pressed:ring-zinc-900 dark:border-zinc-700 dark:aria-pressed:ring-zinc-100"
                  onClick={() => {
                    setShownPath(path);
                    setChosen(true);
                  }}
                >
                  {thumbs[path] === undefined ? null : (
                    <img alt="" src={thumbs[path]} className="h-full w-full object-cover" />
                  )}
                </button>
              ))}
            </div>
          ) : null}
          <ol className="flex max-h-48 flex-col gap-1 overflow-y-auto">
            {job.items.map((entry, index) => {
              const progress = rowProgress(entry, runningId, liveIndex, liveCount);
              return (
                <li key={entry.id}>
                  <button
                    type="button"
                    aria-pressed={entry.id === item?.id}
                    className="flex w-full items-baseline justify-between gap-3 rounded-md px-2 py-1 text-left text-sm hover:bg-zinc-200 aria-pressed:bg-zinc-200 dark:hover:bg-zinc-800 dark:aria-pressed:bg-zinc-800"
                    onClick={() => void pickItem(entry)}
                  >
                    <span className="min-w-0 truncate">
                      {t("flows.item", { index: index + 1 })}: {entry.prompt}
                    </span>
                    <span className="shrink-0 text-zinc-500">
                      {t(`queue.itemStatus.${statusKey(progress.status)}`)} · {progress.done}/
                      {entry.count}
                    </span>
                  </button>
                </li>
              );
            })}
          </ol>
        </>
      )}
    </aside>
  );
}
