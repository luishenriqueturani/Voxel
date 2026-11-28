import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { loadStoredSettings, saveStoredSettings } from "../../native/settings";
import { pickUpscaleFolder } from "../../native/upscale";
import { Button } from "../ui/button";

type UpscaleFolderProps = {
  onError?: (error: unknown) => void;
};

export function UpscaleFolder({ onError }: UpscaleFolderProps) {
  const { t } = useTranslation();
  const [path, setPath] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    void loadStoredSettings()
      .then((stored) => {
        if (!cancelled && stored?.upscaleDir) {
          setPath(stored.upscaleDir);
        }
      })
      .catch((error: unknown) => {
        if (!cancelled) {
          onError?.(error);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [onError]);

  async function apply(next: string | null) {
    setBusy(true);
    try {
      await saveStoredSettings({ upscaleDir: next ?? "" });
      setPath(next);
    } catch (error) {
      onError?.(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex max-w-xl flex-col gap-2 text-sm">
      <p className="font-medium">{t("settings.upscaleFolder")}</p>
      <p className="break-all text-zinc-500">
        {path === null || path === "" ? t("settings.upscaleFolderDefault") : path}
      </p>
      <p className="text-zinc-500">{t("settings.upscaleFolderHint")}</p>
      <div className="flex flex-wrap gap-2">
        <Button
          variant="ghost"
          className="self-start"
          disabled={busy}
          onClick={() => {
            void pickUpscaleFolder(t("settings.upscaleFolderChoose")).then((chosen) => {
              if (chosen !== null) {
                void apply(chosen);
              }
            });
          }}
        >
          {t("settings.upscaleFolderChoose")}
        </Button>
        {path === null || path === "" ? null : (
          <Button variant="ghost" disabled={busy} onClick={() => void apply(null)}>
            {t("settings.upscaleFolderClear")}
          </Button>
        )}
      </div>
    </div>
  );
}
