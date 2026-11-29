import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  addModelsLibrary,
  forgetModelsLibrary,
  listModelsLibraries,
  type ModelsLibraries,
  pickModelsDirectory,
  setModelsDirectory,
} from "../../native/models";
import { Button } from "../ui/button";

type ModelsFolderProps = {
  onChanged?: () => void;
  onError: (error: unknown) => void;
};

export function ModelsFolder({ onChanged, onError }: ModelsFolderProps) {
  const { t } = useTranslation();
  const [libraries, setLibraries] = useState<ModelsLibraries>({ primary: "", extra: [] });
  const [pending, setPending] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const path = libraries.primary;

  useEffect(() => {
    let cancelled = false;
    void listModelsLibraries()
      .then((loaded) => {
        if (!cancelled) {
          setLibraries(loaded);
        }
      })
      .catch((error: unknown) => {
        if (!cancelled) {
          onError(error);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [onError]);

  async function apply(destination: string, moveFiles: boolean) {
    setBusy(true);
    try {
      const next = await setModelsDirectory(destination, moveFiles);
      const listed = await listModelsLibraries();
      if (next !== null) {
        setLibraries({ ...listed, primary: next });
        onChanged?.();
      }
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
      setPending(null);
    }
  }

  async function addExtra() {
    const chosen = await pickModelsDirectory(t("models.addLibrary"));
    if (chosen === null || chosen === path || libraries.extra.includes(chosen)) {
      return;
    }
    setBusy(true);
    try {
      setLibraries(await addModelsLibrary(chosen));
      onChanged?.();
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function forget(extra: string) {
    setBusy(true);
    try {
      setLibraries(await forgetModelsLibrary(extra));
      onChanged?.();
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex max-w-xl flex-col gap-2">
      <p className="text-sm font-medium">{t("models.folder")}</p>
      <p className="break-all text-sm text-zinc-500">
        {path === "" ? t("models.folderDefault") : path}
      </p>
      <p className="text-sm text-zinc-500">{t("models.folderHint")}</p>
      <Button
        variant="ghost"
        className="self-start"
        disabled={busy}
        onClick={() => {
          void pickModelsDirectory(t("models.chooseFolder")).then((chosen) => {
            if (chosen === null || chosen === path) {
              return;
            }
            setPending(chosen);
          });
        }}
      >
        {t("models.chooseFolder")}
      </Button>
      {pending === null ? null : (
        <div className="flex flex-col gap-2 rounded-md border border-zinc-300 p-3 dark:border-zinc-700">
          <p>{t("models.moveLead", { path: pending })}</p>
          <div className="flex flex-wrap gap-2">
            <Button disabled={busy} onClick={() => void apply(pending, true)}>
              {t("models.moveYes")}
            </Button>
            <Button variant="ghost" disabled={busy} onClick={() => void apply(pending, false)}>
              {t("models.moveNo")}
            </Button>
            <Button variant="ghost" disabled={busy} onClick={() => setPending(null)}>
              {t("models.cancel")}
            </Button>
          </div>
        </div>
      )}
      <p className="pt-2 text-sm font-medium">{t("models.folderExtra")}</p>
      <p className="text-sm text-zinc-500">{t("models.folderExtraHint")}</p>
      {libraries.extra.length > 0 ? (
        <ul className="flex flex-col gap-2">
          {libraries.extra.map((extra) => (
            <li key={extra} className="flex items-start justify-between gap-2">
              <span className="min-w-0 break-all text-sm text-zinc-500">{extra}</span>
              <Button
                variant="ghost"
                className="shrink-0"
                disabled={busy}
                onClick={() => void forget(extra)}
              >
                {t("models.forgetLibrary")}
              </Button>
            </li>
          ))}
        </ul>
      ) : null}
      <Button
        variant="ghost"
        className="self-start"
        disabled={busy}
        onClick={() => void addExtra()}
      >
        {t("models.addLibrary")}
      </Button>
    </div>
  );
}
