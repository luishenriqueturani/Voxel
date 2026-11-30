import { useTranslation } from "react-i18next";
import {
  asGenerationPhase,
  GENERATION_PHASES,
  type GenerationPhase,
  phasePercent,
} from "../../lib/generationPhase";

type WorkCardProps = {
  step: number;
  total: number;
  image?: number;
  images?: number;
  phase?: string | null;
};

export function workPercent(step: number, total: number): number {
  if (total <= 0) {
    return 0;
  }
  return Math.min(100, Math.max(0, Math.round((step / total) * 100)));
}

export function WorkCard({ step, total, image = 0, images = 0, phase = null }: WorkCardProps) {
  const { t } = useTranslation();
  const named = asGenerationPhase(phase);
  const percent = named === null ? workPercent(step, total) : phasePercent(named, step, total);
  const title =
    named === null
      ? t("generation.working")
      : t(`generation.phases.${named}`, { defaultValue: t("generation.working") });
  return (
    <div className="absolute inset-0 z-20 flex items-center justify-center bg-black/45 p-6">
      <div
        role="status"
        className="w-80 max-w-full rounded-2xl bg-zinc-950/90 px-6 py-5 text-center shadow-xl"
      >
        <p className="text-sm text-zinc-300">{title}</p>
        {named === null ? null : (
          <p className="mt-1 text-xs text-zinc-400">{t(`generation.hints.${named}`)}</p>
        )}
        <p className="mt-2 text-3xl font-medium text-white">{percent}%</p>
        <div className="mt-4 h-2 overflow-hidden rounded-full bg-zinc-700">
          <div className="h-full rounded-full bg-navy-400" style={{ width: `${percent}%` }} />
        </div>
        {named === null ? null : <PhaseList current={named} />}
        {named !== null && named === "sample" && total > 0 ? (
          <p className="mt-3 text-xs text-zinc-400">{t("generation.step", { step, total })}</p>
        ) : null}
        {images > 1 ? (
          <p className="mt-3 text-xs text-zinc-400">{t("generation.image", { image, images })}</p>
        ) : null}
      </div>
    </div>
  );
}

function PhaseList({ current }: { current: GenerationPhase }) {
  const { t } = useTranslation();
  const active = GENERATION_PHASES.indexOf(current);
  return (
    <ol className="mt-4 flex flex-col gap-1 text-left text-xs">
      {GENERATION_PHASES.map((phase, index) => {
        const done = index < active;
        const here = index === active;
        return (
          <li
            key={phase}
            aria-current={here ? "step" : undefined}
            className={here ? "font-medium text-white" : done ? "text-zinc-300" : "text-zinc-500"}
          >
            {done ? "✓ " : here ? "● " : "○ "}
            {t(`generation.phases.${phase}`)}
          </li>
        );
      })}
    </ol>
  );
}
