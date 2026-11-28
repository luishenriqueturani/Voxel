import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "../../lib/cn";
import { countTag, fileTags, LOG_TAGS, matchesTags } from "../../lib/logTags";
import { type DiagnosticSnapshot, loadDiagnosticSnapshot } from "../../native/diagnosis";
import { openLocalPath } from "../../native/files";
import { Button } from "../ui/button";

type LogsSectionProps = {
  onLoad?: () => Promise<DiagnosticSnapshot | null>;
};

export function LogsSection({ onLoad = loadDiagnosticSnapshot }: LogsSectionProps) {
  const { t } = useTranslation();
  const [snapshot, setSnapshot] = useState<DiagnosticSnapshot | null>(null);
  const [copied, setCopied] = useState(false);
  const [selected, setSelected] = useState<string[]>([]);

  useEffect(() => {
    let cancelled = false;
    void onLoad().then((next) => {
      if (!cancelled) {
        setSnapshot(next);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [onLoad]);

  async function copyReport() {
    if (snapshot === null || snapshot.report === "") {
      return;
    }
    try {
      await navigator.clipboard.writeText(snapshot.report);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  }

  const logs = snapshot?.logs ?? [];
  const visible = logs.filter((file) => matchesTags(file, selected));

  function toggleTag(tag: string) {
    setSelected((current) =>
      current.includes(tag) ? current.filter((item) => item !== tag) : [...current, tag],
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 text-sm">
      <p className="text-zinc-500">{t("settings.logsHint")}</p>
      <div className="flex flex-wrap gap-2">
        <Button onClick={() => void copyReport()} disabled={!snapshot?.report}>
          {copied ? t("settings.reportCopied") : t("settings.copyReport")}
        </Button>
        {snapshot?.logsDir ? (
          <Button variant="ghost" onClick={() => void openLocalPath(snapshot.logsDir)}>
            {t("settings.openLogsFolder")}
          </Button>
        ) : null}
        {snapshot?.debugDir ? (
          <Button variant="ghost" onClick={() => void openLocalPath(snapshot.debugDir)}>
            {t("settings.openDebugFolder")}
          </Button>
        ) : null}
      </div>
      {snapshot?.report ? (
        <pre className="max-h-80 overflow-auto whitespace-pre-wrap rounded-md border border-zinc-200 bg-zinc-50 p-3 dark:border-zinc-800 dark:bg-zinc-950">
          {snapshot.report}
        </pre>
      ) : (
        <p className="text-zinc-500">{t("settings.logsEmpty")}</p>
      )}
      <fieldset>
        <legend className="mb-2 font-medium">{t("settings.logTags")}</legend>
        <div className="flex flex-wrap gap-2">
          {LOG_TAGS.map((tag) => {
            const count = countTag(logs, tag);
            const checked = selected.includes(tag);
            return (
              <button
                key={tag}
                type="button"
                aria-pressed={checked}
                disabled={count === 0}
                onClick={() => toggleTag(tag)}
                className={cn(
                  "rounded-lg border px-3 py-1.5 text-sm transition-colors",
                  checked
                    ? "border-navy-400 bg-navy-500/25 dark:border-navy-300 dark:bg-navy-400/25"
                    : "border-zinc-300 bg-transparent hover:border-navy-400/70 hover:bg-navy-500/10 dark:border-zinc-700 dark:hover:border-navy-500",
                  count === 0 && "pointer-events-none opacity-50",
                )}
              >
                {t(`settings.logTag.${tag}`)} · {count}
              </button>
            );
          })}
        </div>
      </fieldset>
      <h3 className="font-medium">{t("settings.recentLogs")}</h3>
      {visible.length > 0 ? (
        <ul className="flex flex-col gap-1">
          {visible.map((file) => (
            <li key={file.path}>
              <button
                type="button"
                className="flex w-full items-baseline justify-between gap-3 rounded-md px-2 py-1.5 text-left hover:bg-zinc-200 dark:hover:bg-zinc-800"
                onClick={() => void openLocalPath(file.path)}
              >
                <span className="min-w-0 break-all">{file.name}</span>
                <span className="shrink-0 text-zinc-500">
                  {fileTags(file)
                    .map((tag) => t(`settings.logTag.${tag}`))
                    .join(" · ")}{" "}
                  · {sizeLabel(file.bytes)}
                </span>
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-zinc-500">{t("settings.noLogs")}</p>
      )}
    </div>
  );
}

function sizeLabel(bytes: number): string {
  const mib = 1024 * 1024;
  if (bytes >= mib) {
    return `${Math.round(bytes / mib)} MiB`;
  }
  const kib = 1024;
  if (bytes >= kib) {
    return `${Math.round(bytes / kib)} KiB`;
  }
  return `${bytes} B`;
}
