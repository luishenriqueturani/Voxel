import { ChevronLeft } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQueueJob } from "../../hooks/useQueueJob";
import { loadUnfinishedQueueJobs, type QueueJob, resumeQueueJob } from "../../native/queue";
import { Button } from "../ui/button";
import { QueueControls } from "./QueueControls";
import { QueueLivePreview } from "./QueueLivePreview";
import { QueuePicks } from "./QueuePicks";
import { QueueReport } from "./QueueReport";

type QueueViewProps = {
  onBack: () => void;
};

function jobStatusKey(status: string): "paused" | "running" | "pending" {
  if (status === "paused") {
    return "paused";
  }
  if (status === "running") {
    return "running";
  }
  return "pending";
}

export function QueueView({ onBack }: QueueViewProps) {
  const { t } = useTranslation();
  const { job, failure, run, refresh } = useQueueJob(true);
  const [jobs, setJobs] = useState<QueueJob[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [pickFailure, setPickFailure] = useState<string | null>(null);
  const selected = jobs.find((entry) => entry.id === selectedId) ?? job;
  const finished =
    selected !== null && (selected.status === "done" || selected.status === "cancelled");

  useEffect(() => {
    let cancelled = false;
    async function load() {
      try {
        const rows = await loadUnfinishedQueueJobs();
        if (!cancelled) {
          setJobs(rows);
        }
      } catch {
        if (!cancelled) {
          setJobs([]);
        }
      }
    }
    void load();
    const timer = window.setInterval(() => void load(), 2000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, []);

  useEffect(() => {
    if (selectedId !== null && jobs.some((entry) => entry.id === selectedId)) {
      return;
    }
    setSelectedId(jobs[0]?.id ?? job?.id ?? null);
  }, [job, jobs, selectedId]);

  return (
    <div className="flex min-h-0 flex-1 overflow-hidden">
      <section className="flex min-h-0 min-w-0 flex-1 flex-col gap-4 overflow-y-auto p-6">
        <div>
          <Button variant="ghost" onClick={onBack}>
            <ChevronLeft aria-hidden="true" size={16} />
            {t("settings.back")}
          </Button>
        </div>
        <h1 className="text-lg font-semibold">{t("queue.title")}</h1>
        {failure !== null ? <p role="alert">{failure}</p> : null}
        {pickFailure !== null ? <p role="alert">{pickFailure}</p> : null}
        {selected === null ? <p className="text-sm text-zinc-500">{t("queue.empty")}</p> : null}
        {jobs.length > 0 ? (
          <ol className="flex flex-col gap-1">
            <li className="text-sm font-medium">{t("queue.jobs")}</li>
            {jobs.map((entry) => (
              <li key={entry.id} className="flex items-center gap-2">
                <button
                  type="button"
                  aria-pressed={entry.id === selected?.id}
                  className="min-w-0 flex-1 truncate rounded-md px-2 py-1.5 text-left text-sm hover:bg-zinc-200 aria-pressed:bg-zinc-200 dark:hover:bg-zinc-800 dark:aria-pressed:bg-zinc-800"
                  onClick={() => setSelectedId(entry.id)}
                >
                  {entry.name} · {t(`queue.${jobStatusKey(entry.status)}`)}
                </button>
                {entry.status === "paused" ? (
                  <Button
                    variant="ghost"
                    onClick={() =>
                      void run(async () => {
                        const next = await resumeQueueJob(entry.id);
                        setJobs((current) =>
                          current.map((row) => (row.id === next.id ? next : row)),
                        );
                        await refresh();
                        return next;
                      })
                    }
                  >
                    {t("queue.resume")}
                  </Button>
                ) : null}
              </li>
            ))}
          </ol>
        ) : null}
        <QueueControls job={selected} failure={failure} run={run} />
        {finished && selected !== null ? <QueueReport job={selected} /> : null}
        {finished && selected !== null ? (
          <QueuePicks
            job={selected}
            onQueued={(next) => {
              setPickFailure(null);
              void run(async () => next);
            }}
            onFailure={setPickFailure}
          />
        ) : null}
      </section>
      <QueueLivePreview job={selected} />
    </div>
  );
}
