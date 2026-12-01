import { FolderInput, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { weightLabel } from "../../lib/weightFormat";
import {
  type DownloadProgress,
  type HubPackage,
  type ListedModel,
  type ListedReason,
  listModelsLibraries,
  listenToMoveProgress,
  type ModelsLibraries,
  type MoveProgress,
} from "../../native/models";
import { Button } from "../ui/button";
import { Select } from "../ui/select";
import { HubSearch } from "./HubSearch";
import { ModelsFolder } from "./ModelsFolder";

function ignoreFolderError(_error: unknown) {
  return undefined;
}

type ModelsSectionProps = {
  hfTokenConfigured: boolean;
  onHfTokenSave: (token: string) => void;
  onHfTokenClear: () => void;
  models: ListedModel[];
  progress?: DownloadProgress | null;
  queuedIds?: readonly string[];
  onDownload: (id: string) => void;
  onRemove: (filename: string) => void;
  onMove?: (filename: string, library: string) => Promise<void> | void;
  onOpenFolder: () => void;
  onImport: () => void;
  onSearchHub?: (query: string, kind: "all" | "2d" | "3d") => Promise<HubPackage[]>;
  onDownloadHub?: (pkg: HubPackage, library?: string) => Promise<void> | void;
  onFolderChanged?: () => void;
  onFolderError?: (error: unknown) => void;
};

export function ModelsSection({
  hfTokenConfigured,
  onHfTokenSave,
  onHfTokenClear,
  models,
  progress = null,
  queuedIds = [],
  onDownload,
  onRemove,
  onMove,
  onOpenFolder,
  onImport,
  onSearchHub,
  onDownloadHub,
  onFolderChanged,
  onFolderError = ignoreFolderError,
}: ModelsSectionProps) {
  const { t } = useTranslation();
  const [tokenDraft, setTokenDraft] = useState("");
  const [showIncompatible, setShowIncompatible] = useState(false);
  const [pending, setPending] = useState<ListedModel | null>(null);
  const [moving, setMoving] = useState<ListedModel | null>(null);
  const [libraries, setLibraries] = useState<ModelsLibraries>({ primary: "", extra: [] });
  const recommended = models.filter(
    (model) => model.catalog && (showIncompatible || model.compatibility !== "incompatible"),
  );
  const downloaded = models.filter((model) => !model.catalog);
  const canMove = libraries.extra.length > 0 && onMove !== undefined;

  useEffect(() => {
    let cancelled = false;
    void listModelsLibraries()
      .then((loaded) => {
        if (!cancelled) {
          setLibraries(loaded);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <>
      <div className="grid min-h-0 flex-1 grid-cols-2 items-stretch gap-8 text-sm">
        <div className="flex min-h-0 min-w-0 flex-col gap-4 overflow-y-auto">
          <label className="flex max-w-sm flex-col gap-1">
            {t("settings.token")}
            <input
              type="password"
              autoComplete="off"
              value={tokenDraft}
              onChange={(event) => setTokenDraft(event.target.value)}
              className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 dark:border-zinc-700 dark:bg-zinc-950"
            />
          </label>
          <p className="text-zinc-500">{t("settings.tokenHint")}</p>
          {hfTokenConfigured ? <p>{t("settings.tokenSaved")}</p> : null}
          <div className="flex gap-2">
            <Button
              onClick={() => {
                onHfTokenSave(tokenDraft);
                setTokenDraft("");
              }}
              disabled={tokenDraft.trim() === ""}
            >
              {t("settings.tokenSave")}
            </Button>
            {hfTokenConfigured ? (
              <Button variant="ghost" onClick={onHfTokenClear}>
                {t("settings.tokenClear")}
              </Button>
            ) : null}
          </div>
          <div className="flex flex-wrap gap-2">
            <Button variant="ghost" onClick={onImport}>
              {t("models.import")}
            </Button>
            <Button variant="ghost" onClick={onOpenFolder}>
              {t("models.openFolder")}
            </Button>
          </div>
          <ModelsFolder
            onChanged={() => {
              onFolderChanged?.();
              void listModelsLibraries()
                .then(setLibraries)
                .catch(() => undefined);
            }}
            onError={onFolderError}
          />
          <section className="flex flex-col gap-3">
            <h3 className="font-medium">{t("models.downloaded")}</h3>
            {downloaded.length === 0 ? (
              <p className="text-zinc-500">{t("models.downloadedEmpty")}</p>
            ) : (
              <ModelList
                models={downloaded}
                progress={progress}
                queuedIds={queuedIds}
                canMove={canMove}
                onDownload={setPending}
                onMove={setMoving}
                onRemove={onRemove}
              />
            )}
          </section>
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={showIncompatible}
              onChange={(event) => setShowIncompatible(event.target.checked)}
            />
            {t("models.showIncompatible")}
          </label>
          <section className="flex flex-col gap-3">
            <h3 className="font-medium">{t("models.recommended")}</h3>
            <ModelList
              models={recommended}
              progress={progress}
              queuedIds={queuedIds}
              canMove={canMove}
              onDownload={setPending}
              onMove={setMoving}
              onRemove={onRemove}
            />
          </section>
          {pending ? (
            <DownloadDialog
              model={pending}
              onCancel={() => setPending(null)}
              onConfirm={() => {
                onDownload(pending.id);
                setPending(null);
              }}
            />
          ) : null}
        </div>
        <div className="flex min-h-0 min-w-0 flex-col border-l border-zinc-200 pl-8 dark:border-zinc-800">
          <HubSearch
            hfTokenConfigured={hfTokenConfigured}
            progress={progress}
            onSearch={onSearchHub}
            queuedIds={queuedIds}
            onDownload={onDownloadHub}
          />
        </div>
      </div>
      {moving && onMove ? (
        <MoveDialog
          model={moving}
          libraries={libraries}
          onCancel={() => setMoving(null)}
          onConfirm={async (library) => {
            await onMove(moving.filename, library);
            setMoving(null);
          }}
        />
      ) : null}
    </>
  );
}

function ModelList({
  models,
  progress,
  queuedIds,
  canMove,
  onDownload,
  onMove,
  onRemove,
}: {
  models: ListedModel[];
  progress: DownloadProgress | null;
  queuedIds: readonly string[];
  canMove: boolean;
  onDownload: (model: ListedModel) => void;
  onMove: (model: ListedModel) => void;
  onRemove: (filename: string) => void;
}) {
  const { t } = useTranslation();
  return (
    <ul className="flex flex-col gap-3">
      {models.map((model) => (
        <li key={model.id} className="rounded-md border border-zinc-200 p-3 dark:border-zinc-800">
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0 flex-1 break-words">
              <p className="font-medium">{model.name}</p>
              <p className="text-zinc-500">
                {t(`models.seals.${model.compatibility}`)}
                {model.reason ? ` — ${reasonText(t, model.reason)}` : ""}
              </p>
              <FormatLine name={model.filename} />
              <p className="text-zinc-500">{formatBytes(model.bytes)}</p>
              {model.architecture ? (
                <p className="text-zinc-500">
                  {t("models.architecture", { name: model.architecture })}
                </p>
              ) : null}
              {model.path ? (
                <p className="break-all text-zinc-500" title={model.path}>
                  {t("models.path", { path: model.path })}
                </p>
              ) : null}
            </div>
            <div className="flex gap-2">
              {model.catalog && !model.installed && progress?.modelId !== model.id ? (
                queuedIds.includes(model.id) ? (
                  <p className="text-zinc-500">{t("models.queued")}</p>
                ) : (
                  <Button
                    aria-label={`${t("models.download")} ${model.name}`}
                    onClick={() => onDownload(model)}
                  >
                    {t("models.download")}
                  </Button>
                )
              ) : null}
              {model.installed && canMove ? (
                <Button
                  variant="ghost"
                  className="px-2"
                  aria-label={`${t("models.moveModel")} ${model.name}`}
                  title={t("models.moveModel")}
                  onClick={() => onMove(model)}
                >
                  <FolderInput aria-hidden="true" size={16} />
                  <span className="sr-only">{t("models.moveModel")}</span>
                </Button>
              ) : null}
              {model.installed ? (
                <Button
                  variant="ghost"
                  className="px-2"
                  aria-label={`${t("models.remove")} ${model.name}`}
                  onClick={() => onRemove(model.filename)}
                >
                  <Trash2 aria-hidden="true" size={16} />
                </Button>
              ) : null}
            </div>
          </div>
          {progress?.modelId === model.id ? <DownloadBar progress={progress} /> : null}
        </li>
      ))}
    </ul>
  );
}

function DownloadBar({ progress }: { progress: DownloadProgress }) {
  const { t } = useTranslation();
  const percent = percentOf(progress);
  const hashing = progress.phase === "verify" && progress.total > 0;
  const verifying = !hashing && progress.total > 0 && progress.received >= progress.total;
  const label = hashing
    ? t("models.verifyingProgress", {
        received: formatBytes(progress.received),
        total: formatBytes(progress.total),
      })
    : verifying
      ? t("models.verifying")
      : progress.total <= 0
        ? t("models.downloading")
        : t("models.progress", {
            received: formatBytes(progress.received),
            total: formatBytes(progress.total),
          });
  return (
    <div className="mt-2">
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent}
        aria-label={t("models.downloading")}
        className="h-1.5 overflow-hidden rounded bg-zinc-200 dark:bg-zinc-800"
      >
        <div className="h-full bg-zinc-900 dark:bg-zinc-100" style={{ width: `${percent}%` }} />
      </div>
      <p className="mt-1 text-zinc-500">{label}</p>
    </div>
  );
}

function percentOf(progress: { received: number; total: number }): number {
  if (progress.total <= 0) {
    return 0;
  }
  return Math.min(100, Math.round((progress.received / progress.total) * 100));
}

function MoveDialog({
  model,
  libraries,
  onCancel,
  onConfirm,
}: {
  model: ListedModel;
  libraries: ModelsLibraries;
  onCancel: () => void;
  onConfirm: (library: string) => Promise<void> | void;
}) {
  const { t } = useTranslation();
  const current = libraryOf(model.path, libraries);
  const options = [libraries.primary, ...libraries.extra]
    .filter((path) => path !== "" && path !== current)
    .map((path) => ({
      value: path,
      label: path === libraries.primary ? `${path} · ${t("models.libraryPrimary")}` : path,
    }));
  const [library, setLibrary] = useState(options[0]?.value ?? "");
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  const [progress, setProgress] = useState<MoveProgress>({
    received: 0,
    total: model.bytes,
  });

  useEffect(() => {
    let stop: () => void = () => undefined;
    void listenToMoveProgress((next) => {
      setProgress(next);
    }).then((unlisten) => {
      stop = unlisten;
    });
    return () => {
      stop();
    };
  }, []);

  async function confirm() {
    if (library === "" || busy) {
      return;
    }
    setBusy(true);
    setFailure("");
    setProgress({ received: 0, total: model.bytes });
    try {
      await onConfirm(library);
    } catch (error: unknown) {
      setFailure(error instanceof Error ? error.message : String(error));
      setBusy(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-6">
      <button
        type="button"
        aria-label={t("models.cancel")}
        className="absolute inset-0 bg-black/50"
        disabled={busy}
        onClick={onCancel}
      />
      <div
        role="dialog"
        aria-labelledby="model-move-title"
        aria-busy={busy}
        className="relative z-10 flex w-full max-w-md flex-col gap-3 rounded-md border border-zinc-300 bg-white p-4 dark:border-zinc-700 dark:bg-zinc-950"
      >
        <h3 id="model-move-title" className="font-medium">
          {t("models.moveModelTitle", { name: model.name })}
        </h3>
        {options.length === 0 ? (
          <p>{t("models.moveModelEmpty")}</p>
        ) : (
          <>
            <p>{t("models.moveModelLead")}</p>
            <span className="flex flex-col gap-1 text-sm">
              {t("models.library")}
              <Select
                aria-label={t("models.library")}
                value={library}
                options={options}
                onChange={setLibrary}
                disabled={busy}
              />
            </span>
          </>
        )}
        {failure === "" ? null : <p className="text-red-700 dark:text-red-300">{failure}</p>}
        {busy ? <MoveBar progress={progress} /> : null}
        <div className="flex gap-2">
          <Button variant="ghost" disabled={busy} onClick={onCancel}>
            {t("models.cancel")}
          </Button>
          {options.length === 0 ? null : (
            <Button disabled={library === "" || busy} onClick={() => void confirm()}>
              {busy ? t("models.moving") : t("models.moveModelConfirm")}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

function MoveBar({ progress }: { progress: MoveProgress }) {
  const { t } = useTranslation();
  const percent = percentOf(progress);
  const label =
    progress.total <= 0
      ? t("models.moving")
      : t("models.progress", {
          received: formatBytes(progress.received),
          total: formatBytes(progress.total),
        });
  return (
    <div>
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent}
        aria-label={t("models.moving")}
        className="h-1.5 overflow-hidden rounded bg-zinc-200 dark:bg-zinc-800"
      >
        <div className="h-full bg-zinc-900 dark:bg-zinc-100" style={{ width: `${percent}%` }} />
      </div>
      <p className="mt-1 text-zinc-500">{label}</p>
    </div>
  );
}

function libraryOf(path: string | null, libraries: ModelsLibraries): string {
  const listed = [libraries.primary, ...libraries.extra]
    .filter((item) => item !== "")
    .sort((left, right) => right.length - left.length);
  if (path === null) {
    return libraries.primary;
  }
  return listed.find((item) => path === item || path.startsWith(`${item}/`)) ?? libraries.primary;
}

function DownloadDialog({
  model,
  onCancel,
  onConfirm,
}: {
  model: ListedModel;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const { t } = useTranslation();
  const incompatible = model.compatibility === "incompatible";
  const [accepted, setAccepted] = useState(false);
  return (
    <div
      role="dialog"
      aria-labelledby="model-license-title"
      className="flex flex-col gap-3 rounded-md border border-zinc-300 p-4 dark:border-zinc-700"
    >
      <h3 id="model-license-title" className="font-medium">
        {t("models.licenseTitle", { name: model.name })}
      </h3>
      <p>{model.license || t("models.licenseUnknown")}</p>
      {incompatible ? (
        <>
          <p>{t("models.incompatibleWarning")}</p>
          {model.reason ? <p>{reasonText(t, model.reason)}</p> : null}
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={accepted}
              onChange={(event) => setAccepted(event.target.checked)}
            />
            {t("models.understand")}
          </label>
        </>
      ) : null}
      <div className="flex gap-2">
        <Button variant="ghost" onClick={onCancel}>
          {t("models.cancel")}
        </Button>
        <Button disabled={incompatible && !accepted} onClick={onConfirm}>
          {incompatible ? t("models.confirmAnyway") : t("models.confirmDownload")}
        </Button>
      </div>
    </div>
  );
}

function FormatLine({ name }: { name: string }) {
  const label = weightLabel(name);
  if (label === "") {
    return null;
  }
  return <p className="text-zinc-500">{label}</p>;
}

function reasonText(
  t: (key: string, values?: Record<string, string>) => string,
  reason: ListedReason,
): string {
  return t(`models.reasons.${reason.code}`, {
    required: formatBytes(reason.requiredBytes ?? 0),
    available: formatBytes(reason.availableBytes ?? 0),
    proven: formatBytes(reason.provenBytes ?? 0),
  });
}

function formatBytes(bytes: number): string {
  const gib = 1024 * 1024 * 1024;
  if (bytes >= gib) {
    return `${(bytes / gib).toFixed(1)} GiB`;
  }
  const mib = 1024 * 1024;
  if (bytes >= mib) {
    return `${Math.round(bytes / mib)} MiB`;
  }
  return `${bytes} B`;
}
