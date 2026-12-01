import type { TFunction } from "i18next";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  type HubKind,
  loadHubKind,
  loadHubSearches,
  rememberHubSearch,
  saveHubKind,
} from "../../lib/hubPrefs";
import { formatSource, runtimeBlock, weightLabel } from "../../lib/weightFormat";
import {
  type DownloadProgress,
  downloadHubModel,
  type HubPackage,
  type HubPart,
  listModelsLibraries,
  type ModelsLibraries,
  recommendModelsLibrary,
  searchHubModels,
} from "../../native/models";
import { Button } from "../ui/button";
import { ChoiceBlock, ChoiceGroup } from "../ui/choice";
import { Select, type SelectOption } from "../ui/select";

type HubSearchProps = {
  hfTokenConfigured: boolean;
  progress?: DownloadProgress | null;
  queuedIds?: readonly string[];
  onSearch?: (query: string, kind: HubKind) => Promise<HubPackage[]>;
  onDownload?: (pkg: HubPackage, library?: string) => Promise<void> | void;
};

const KINDS: readonly HubKind[] = ["all", "2d", "3d"];
const KIND_LABEL: Record<HubKind, "kindAll" | "kind2d" | "kind3d"> = {
  all: "kindAll",
  "2d": "kind2d",
  "3d": "kind3d",
};

async function downloadPackage(pkg: HubPackage, library = ""): Promise<void> {
  for (const part of pkg.parts) {
    await downloadHubModel(part, pkg, library);
  }
}

function packageHint(pkg: HubPackage): string {
  return `${pkg.repo} ${pkg.name} ${pkg.opener} ${pkg.extras ?? ""}`;
}

export function HubSearch({
  hfTokenConfigured,
  progress = null,
  queuedIds = [],
  onSearch,
  onDownload = downloadPackage,
}: HubSearchProps) {
  const { t } = useTranslation();
  const lookup = onSearch ?? searchHubModels;
  const lookupRef = useRef(lookup);
  lookupRef.current = lookup;
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<HubKind>(loadHubKind);
  const [history, setHistory] = useState(loadHubSearches);
  const [suggest, setSuggest] = useState(false);
  const [packages, setPackages] = useState<HubPackage[]>([]);
  const [searching, setSearching] = useState(false);
  const [searched, setSearched] = useState(false);
  const [failure, setFailure] = useState("");
  const [pending, setPending] = useState<HubPackage | null>(null);
  const [libraries, setLibraries] = useState<ModelsLibraries>({ primary: "", extra: [] });
  const [library, setLibrary] = useState("");
  const [recommended, setRecommended] = useState("");
  const queryRef = useRef(query);
  queryRef.current = query;

  async function runSearch(term: string, nextKind: HubKind) {
    setSearching(true);
    setFailure("");
    try {
      setPackages(await lookupRef.current(term.trim(), nextKind));
      setSearched(true);
      if (term.trim() !== "") {
        setHistory(rememberHubSearch(term));
      }
    } catch (error: unknown) {
      setPackages([]);
      setSearched(true);
      setFailure(error instanceof Error ? error.message : String(error));
    } finally {
      setSearching(false);
    }
  }

  useEffect(() => {
    let cancelled = false;
    setSearching(true);
    setFailure("");
    void lookupRef
      .current(queryRef.current.trim(), kind)
      .then((found) => {
        if (!cancelled) {
          setPackages(found);
          setSearched(true);
        }
      })
      .catch((error: unknown) => {
        if (!cancelled) {
          setPackages([]);
          setSearched(true);
          setFailure(error instanceof Error ? error.message : String(error));
        }
      })
      .finally(() => {
        if (!cancelled) {
          setSearching(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [kind]);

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

  useEffect(() => {
    if (pending === null) {
      setLibrary("");
      setRecommended("");
      return;
    }
    let cancelled = false;
    void recommendModelsLibrary(packageHint(pending))
      .then((path) => {
        if (cancelled || path === null) {
          return;
        }
        setRecommended(path);
        setLibrary((current) => (current === "" ? path : current));
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [pending]);

  function chooseKind(next: HubKind) {
    saveHubKind(next);
    setKind(next);
  }

  async function confirm(pkg: HubPackage) {
    setPending(null);
    setFailure("");
    try {
      await onDownload(pkg, library);
    } catch (error: unknown) {
      setFailure(error instanceof Error ? error.message : String(error));
    }
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <ChoiceGroup legend={t("models.kind")} columns={3}>
        {KINDS.map((item) => (
          <ChoiceBlock
            key={item}
            name="hub-kind"
            value={item}
            checked={kind === item}
            label={t(`models.${KIND_LABEL[item]}`)}
            onChange={chooseKind}
          />
        ))}
      </ChoiceGroup>
      <form
        className="flex items-end gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          void runSearch(query, kind);
        }}
      >
        <label className="relative flex flex-1 flex-col gap-1">
          {t("models.search")}
          <input
            role="combobox"
            aria-expanded={suggest}
            aria-controls="hub-recent-searches"
            aria-autocomplete="list"
            value={query}
            placeholder={t("models.searchPlaceholder")}
            onChange={(event) => setQuery(event.target.value)}
            onFocus={() => setSuggest(true)}
            onBlur={() => setSuggest(false)}
            className="rounded-lg border border-zinc-300 bg-transparent px-3 py-2 dark:border-zinc-700"
          />
          {suggest && history.length > 0 ? (
            <div
              id="hub-recent-searches"
              role="listbox"
              aria-label={t("models.recentSearches")}
              className="absolute top-full z-20 mt-1 w-full rounded-lg border border-zinc-300 bg-white p-1 shadow-lg dark:border-navy-400 dark:bg-navy-900"
            >
              {history.map((term) => (
                <button
                  key={term}
                  type="button"
                  role="option"
                  className="flex w-full rounded-md px-3 py-2 text-left text-sm hover:bg-navy-500/10 dark:hover:bg-navy-500/20"
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => {
                    setQuery(term);
                    setSuggest(false);
                    void runSearch(term, kind);
                  }}
                >
                  {term}
                </button>
              ))}
            </div>
          ) : null}
        </label>
        <Button type="submit" disabled={searching}>
          {searching ? t("models.searching") : t("models.search")}
        </Button>
      </form>
      <HubStatus packages={packages} progress={progress} failure={failure} />
      <div className="min-h-0 flex-1 overflow-y-auto rounded-md border border-zinc-200 p-2 dark:border-zinc-800">
        {searched && packages.length === 0 && !failure ? (
          <p className="text-zinc-500">{t("models.searchEmpty")}</p>
        ) : null}
        <ul className="flex flex-col gap-4">
          {groupByRepo(packages).map((group) => (
            <li
              key={group.repo}
              className="overflow-hidden rounded-lg border border-zinc-200 dark:border-zinc-800"
            >
              {group.thumbnail ? (
                <img
                  src={group.thumbnail}
                  alt=""
                  aria-hidden="true"
                  className="aspect-[1.91/1] w-full bg-zinc-200 object-cover dark:bg-zinc-800"
                  onError={(event) => {
                    event.currentTarget.style.display = "none";
                  }}
                />
              ) : null}
              <p className="min-w-0 break-words px-4 pt-3 font-medium">{group.repo}</p>
              <ul className="flex flex-col gap-3 p-4 pt-2">
                {group.items.map((pkg) => (
                  <PackageCard
                    key={packageKey(pkg)}
                    pkg={pkg}
                    hfTokenConfigured={hfTokenConfigured}
                    progress={progress}
                    queuedIds={queuedIds}
                    onChoose={() => setPending(pkg)}
                  />
                ))}
              </ul>
            </li>
          ))}
        </ul>
      </div>
      {pending ? (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-6">
          <button
            type="button"
            aria-label={t("models.cancel")}
            className="absolute inset-0 bg-black/50"
            onClick={() => setPending(null)}
          />
          <div
            role="dialog"
            aria-labelledby="hub-license-title"
            className="relative z-10 flex w-full max-w-md flex-col gap-3 rounded-md border border-zinc-300 bg-white p-4 dark:border-zinc-700 dark:bg-zinc-950"
          >
            <h3 id="hub-license-title" className="font-medium">
              {t("models.licenseTitle", { name: pending.name })}
            </h3>
            <p>{pending.license || t("models.licenseUnknown")}</p>
            <FormatNote pkg={pending} />
            <p>{t("models.unmeasuredWarning")}</p>
            {libraries.primary !== "" ? (
              <span className="flex flex-col gap-1 text-sm">
                {t("models.library")}
                <Select
                  aria-label={t("models.library")}
                  value={library || libraries.primary}
                  options={libraryOptions(libraries, recommended, t)}
                  onChange={setLibrary}
                />
                {recommended === "" ? null : (
                  <span className="text-zinc-500">{t("models.libraryHint")}</span>
                )}
              </span>
            ) : null}
            <div className="flex gap-2">
              <Button variant="ghost" onClick={() => setPending(null)}>
                {t("models.cancel")}
              </Button>
              <Button onClick={() => confirm(pending)}>{t("models.confirmDownload")}</Button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}

function PackageCard({
  pkg,
  hfTokenConfigured,
  progress,
  queuedIds,
  onChoose,
}: {
  pkg: HubPackage;
  hfTokenConfigured: boolean;
  progress: DownloadProgress | null;
  queuedIds: readonly string[];
  onChoose: () => void;
}) {
  const { t } = useTranslation();
  const blocked = pkg.gated && !hfTokenConfigured;
  const active = pkg.parts.some((part) => hubId(part) === progress?.modelId);
  const queued = pkg.parts.some((part) => queuedIds.includes(hubId(part)));
  const total = pkg.parts.reduce((sum, part) => sum + part.bytes, 0);
  return (
    <li className="rounded-md border border-zinc-200 p-4 dark:border-zinc-800">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0 flex-1 break-words">
          <p className="font-medium">{pkg.name}</p>
          {pkg.folder === "" ? null : <p className="text-zinc-500">{pkg.folder}</p>}
          <p className="text-zinc-500">{formatBytes(total)}</p>
          <ul className="mt-2 flex flex-col gap-1">
            {pkg.parts.map((part) => (
              <li key={part.filename}>{partLine(part, t)}</li>
            ))}
          </ul>
          <p className="text-zinc-500">{pkg.license || t("models.licenseUnknown")}</p>
          <FormatNote pkg={pkg} />
          <p>{t("models.unmeasured")}</p>
          {pkg.extras === "included" ? <p>{t("models.extrasIncluded")}</p> : null}
          {pkg.extras === "borrowed" ? <p>{t("models.extrasBorrowed")}</p> : null}
          {pkg.extras === "lora" ? <p>{t("models.extrasLora")}</p> : null}
          {blocked ? <p>{t("models.gatedToken")}</p> : null}
        </div>
        {active ? null : queued ? (
          <p className="text-zinc-500">{t("models.queued")}</p>
        ) : (
          <Button
            aria-label={`${t("models.download")} ${pkg.name}`}
            disabled={blocked}
            onClick={onChoose}
          >
            {t("models.download")}
          </Button>
        )}
      </div>
      {active && progress ? <DownloadBar progress={progress} /> : null}
    </li>
  );
}

function FormatNote({ pkg }: { pkg: HubPackage }) {
  const { t } = useTranslation();
  const source = formatSource(pkg);
  const format = weightLabel(source);
  const block = runtimeBlock(source);
  return (
    <>
      {format === "" ? null : <p className="text-zinc-500">{format}</p>}
      {block === null ? null : <p className="text-zinc-500">{t(`models.reasons.${block}`)}</p>}
    </>
  );
}

function hubId(part: HubPart): string {
  return `${part.repo}/${part.filename}`;
}

function packageKey(pkg: HubPackage): string {
  return `${pkg.repo}/${pkg.opener}/${pkg.marker}/${pkg.name}`;
}

function groupByRepo(
  packages: HubPackage[],
): { repo: string; thumbnail: string; items: HubPackage[] }[] {
  const groups: { repo: string; thumbnail: string; items: HubPackage[] }[] = [];
  const at = new Map<string, number>();
  for (const pkg of packages) {
    const index = at.get(pkg.repo);
    const thumbnail = pkg.thumbnail ?? "";
    if (index === undefined) {
      at.set(pkg.repo, groups.length);
      groups.push({ repo: pkg.repo, thumbnail, items: [pkg] });
      continue;
    }
    const group = groups[index];
    if (group === undefined) {
      continue;
    }
    group.items.push(pkg);
    if (!group.thumbnail && thumbnail) {
      group.thumbnail = thumbnail;
    }
  }
  return groups;
}

function partLine(part: HubPart, t: TFunction): string {
  const role = t(`models.roles.${part.role}`);
  const size = formatBytes(part.bytes);
  if (part.shardIndex !== null && part.shardCount !== null) {
    return t("models.partShard", {
      role,
      index: part.shardIndex,
      total: part.shardCount,
      size,
    });
  }
  return t("models.partLine", { role, size });
}

function HubStatus({
  packages,
  progress,
  failure,
}: {
  packages: HubPackage[];
  progress: DownloadProgress | null;
  failure: string;
}) {
  const current =
    packages.find((pkg) => pkg.parts.some((part) => hubId(part) === progress?.modelId)) ?? null;
  if (!failure && !current) {
    return null;
  }
  return (
    <div
      aria-live="polite"
      className="sticky top-0 z-10 flex flex-col gap-1 rounded-md border border-zinc-300 bg-zinc-50 p-3 dark:border-zinc-700 dark:bg-zinc-950"
    >
      {current ? <p className="font-medium">{current.name}</p> : null}
      {failure ? <p className="text-red-700 dark:text-red-300">{failure}</p> : null}
      {current && progress ? <DownloadBar progress={progress} /> : null}
    </div>
  );
}

function DownloadBar({ progress }: { progress: DownloadProgress }) {
  const { t } = useTranslation();
  const percent =
    progress.total <= 0 ? 0 : Math.min(100, Math.round((progress.received / progress.total) * 100));
  const hashing = progress.phase === "verify" && progress.total > 0;
  const verifying = !hashing && progress.total > 0 && progress.received >= progress.total;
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
      <p className="mt-1 text-zinc-500">
        {hashing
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
                })}
      </p>
    </div>
  );
}

function libraryOptions(
  libraries: ModelsLibraries,
  recommended: string,
  t: TFunction,
): SelectOption[] {
  const paths = [libraries.primary, ...libraries.extra].filter((path) => path !== "");
  return paths.map((path) => {
    const tags: string[] = [];
    if (path === libraries.primary) {
      tags.push(t("models.libraryPrimary"));
    }
    if (path === recommended) {
      tags.push(t("models.libraryRecommended"));
    }
    return {
      value: path,
      label: tags.length === 0 ? path : `${path} · ${tags.join(" · ")}`,
    };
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
