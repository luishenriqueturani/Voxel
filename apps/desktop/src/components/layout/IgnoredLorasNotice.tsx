import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listenToIgnoredLoras } from "../../native/generation";

export function IgnoredLorasNotice() {
  const { t } = useTranslation();
  const [files, setFiles] = useState<string[]>([]);

  useEffect(() => {
    let stop: (() => void) | undefined;
    let cancelled = false;
    void listenToIgnoredLoras((next) => {
      setFiles((current) => {
        const fresh = next.filter((file) => !current.includes(file));
        return fresh.length === 0 ? current : [...current, ...fresh];
      });
    }).then((unlisten) => {
      if (cancelled) {
        unlisten();
      } else {
        stop = unlisten;
      }
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, []);

  if (files.length === 0) {
    return null;
  }
  return (
    <div
      role="status"
      className="flex items-start gap-4 border-b border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-950 dark:border-amber-800 dark:bg-amber-950 dark:text-amber-100"
    >
      <p className="flex-1">
        {t("loraIgnored.body", { count: files.length, names: files.join(", ") })}
      </p>
      <button
        type="button"
        className="shrink-0 rounded-md border border-amber-400 px-3 py-1 dark:border-amber-700"
        onClick={() => setFiles([])}
      >
        {t("loraIgnored.dismiss")}
      </button>
    </div>
  );
}
