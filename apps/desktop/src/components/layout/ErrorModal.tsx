import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { adviceFromLog, queryFromLog, searchUrl } from "../../lib/errorSearch";
import { recordDebug } from "../../native/debugReport";
import {
  type ErrorOpinion,
  requestErrorOpinion,
  type SearchHit,
  searchError,
} from "../../native/errorSearch";
import { openWebUrl } from "../../native/files";
import { Button } from "../ui/button";

type ErrorModalProps = {
  summary: string;
  log: string;
  copied: boolean;
  onCopy: () => void;
  onOpenLog: () => void;
  onOpenDiagnosis: () => void;
  onRestoreRecommended?: () => void;
  onSafeRetry?: () => void;
  onClose: () => void;
};

type SearchStep = "idle" | "confirm" | "copied" | "searching";
type OpinionStep = "idle" | "confirm" | "working";

export function ErrorModal({
  summary,
  log,
  copied,
  onCopy,
  onOpenLog,
  onOpenDiagnosis,
  onRestoreRecommended,
  onSafeRetry,
  onClose,
}: ErrorModalProps) {
  const { t } = useTranslation();
  const dialogRef = useRef<HTMLElement>(null);
  const [searchStep, setSearchStep] = useState<SearchStep>("idle");
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const [canOpinion, setCanOpinion] = useState(false);
  const [opinionStep, setOpinionStep] = useState<OpinionStep>("idle");
  const [opinion, setOpinion] = useState<ErrorOpinion | null>(null);
  const advice = adviceFromLog(log);
  const query = queryFromLog(log);
  const canSearch = query !== null;

  useEffect(() => {
    dialogRef.current?.focus();
    void recordDebug(summary, log);
    setSearchStep("idle");
    setHits(null);
    setCanOpinion(false);
    setOpinionStep("idle");
    setOpinion(null);
  }, [log, summary]);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        onClose();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  async function openBrowser() {
    if (query === null) {
      return;
    }
    try {
      await openWebUrl(searchUrl(query));
      setSearchStep("idle");
    } catch {
      try {
        await navigator.clipboard.writeText(query);
        setSearchStep("copied");
      } catch {
        setSearchStep("idle");
      }
    }
  }

  async function runSearch() {
    if (query === null) {
      return;
    }
    setSearchStep("searching");
    try {
      const outcome = await searchError(query);
      if (outcome !== null && outcome.hits.length > 0) {
        setHits(outcome.hits);
        setCanOpinion(outcome.canOpinion);
        setSearchStep("idle");
        return;
      }
    } catch {
      // Sem rede: nível 0, o navegador do usuário.
    }
    await openBrowser();
  }

  async function runOpinion() {
    if (hits === null || hits.length === 0) {
      return;
    }
    setOpinionStep("working");
    try {
      const next = await requestErrorOpinion(log, hits);
      if (next !== null) {
        setOpinion(next);
        setOpinionStep("idle");
        return;
      }
    } catch {
      // Sem modelo ou JSON inválido: as fontes continuam visíveis.
    }
    setOpinionStep("idle");
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-6">
      <button
        type="button"
        aria-label={t("error.dismiss")}
        className="absolute inset-0 bg-black/50"
        onClick={onClose}
      />
      <section
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="error-dialog-title"
        tabIndex={-1}
        className="relative z-10 flex max-h-full w-full max-w-xl flex-col gap-4 overflow-hidden rounded-lg border border-zinc-200 bg-white p-5 shadow-lg outline-none dark:border-zinc-800 dark:bg-zinc-950"
      >
        <div className="flex flex-col gap-2">
          <h2 id="error-dialog-title" className="text-lg font-semibold">
            {t("error.title")}
          </h2>
          <p>{summary}</p>
          {advice === "ok" ? <p>{t("error.configOk")}</p> : null}
          {advice !== null && advice !== "ok" ? <p>{advice}</p> : null}
          {searchStep === "confirm" && query !== null ? <p>{t("error.searchConfirm")}</p> : null}
          {opinionStep === "confirm" ? <p>{t("error.opinionConfirm")}</p> : null}
        </div>
        <section
          aria-label={t("error.log")}
          className="max-h-64 overflow-auto rounded-md bg-zinc-100 dark:bg-zinc-900"
        >
          <pre className="whitespace-pre-wrap p-3 font-mono text-xs text-zinc-800 dark:text-zinc-200">
            {log}
          </pre>
        </section>
        {hits !== null ? <SourceList hits={hits} /> : null}
        {opinion !== null ? <OpinionCard opinion={opinion} /> : null}
        <div className="flex flex-wrap gap-2">
          <Button onClick={onCopy}>{copied ? t("error.copied") : t("error.copy")}</Button>
          <Button variant="ghost" onClick={onOpenLog}>
            {t("error.openLog")}
          </Button>
          {onSafeRetry ? <Button onClick={onSafeRetry}>{t("error.retrySafe")}</Button> : null}
          <Button variant="ghost" onClick={onOpenDiagnosis}>
            {t("error.openDiagnosis")}
          </Button>
          {onRestoreRecommended ? (
            <Button onClick={onRestoreRecommended}>{t("error.restore")}</Button>
          ) : null}
          {canSearch && searchStep === "idle" && hits === null ? (
            <Button variant="ghost" onClick={() => setSearchStep("confirm")}>
              {t("error.search")}
            </Button>
          ) : null}
          {searchStep === "copied" ? (
            <Button variant="ghost" disabled>
              {t("error.searchCopied")}
            </Button>
          ) : null}
          {searchStep === "confirm" ? (
            <Button onClick={() => void runSearch()}>{t("error.searchOpen")}</Button>
          ) : null}
          {searchStep === "searching" ? <Button disabled>{t("error.searchWorking")}</Button> : null}
          {canOpinion && hits !== null && opinion === null && opinionStep === "idle" ? (
            <Button variant="ghost" onClick={() => setOpinionStep("confirm")}>
              {t("error.opinion")}
            </Button>
          ) : null}
          {opinionStep === "confirm" ? (
            <Button onClick={() => void runOpinion()}>{t("error.opinionOpen")}</Button>
          ) : null}
          {opinionStep === "working" ? <Button disabled>{t("error.opinionWorking")}</Button> : null}
          <Button variant="ghost" onClick={onClose}>
            {t("error.close")}
          </Button>
        </div>
      </section>
    </div>
  );
}

function SourceList({ hits }: { hits: SearchHit[] }) {
  const { t } = useTranslation();
  return (
    <section aria-label={t("error.searchSources")} className="flex flex-col gap-2">
      <h3 className="text-sm font-semibold">{t("error.searchSources")}</h3>
      <ul className="flex flex-col gap-1">
        {hits.map((hit) => (
          <li key={hit.url}>
            <button
              type="button"
              className="text-left text-sm text-zinc-800 underline dark:text-zinc-200"
              onClick={() => void openWebUrl(hit.url)}
            >
              {hit.title}
            </button>
            <p className="text-xs text-zinc-500">{hit.source}</p>
          </li>
        ))}
      </ul>
    </section>
  );
}

function OpinionCard({ opinion }: { opinion: ErrorOpinion }) {
  const { t } = useTranslation();
  const confidenceKey = `error.confidence.${opinion.confianca}`;
  const confidence = t(confidenceKey);
  return (
    <section aria-label={t("error.opinion")} className="flex flex-col gap-1 text-sm">
      <p>
        <span className="font-semibold">{t("error.opinionCause")}: </span>
        {opinion.causa}
      </p>
      {opinion.driver !== "" ? (
        <p>
          <span className="font-semibold">{t("error.opinionDriver")}: </span>
          {opinion.driver}
        </p>
      ) : null}
      <p>
        <span className="font-semibold">{t("error.opinionAction")}: </span>
        {opinion.acao}
      </p>
      <p>
        <span className="font-semibold">{t("error.opinionConfidence")}: </span>
        {confidence === confidenceKey ? opinion.confianca : confidence}
      </p>
    </section>
  );
}
