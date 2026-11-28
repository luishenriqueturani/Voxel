import { useTranslation } from "react-i18next";

type WorkCardProps = {
  step: number;
  total: number;
  image?: number;
  images?: number;
};

export function workPercent(step: number, total: number): number {
  if (total <= 0) {
    return 0;
  }
  return Math.min(100, Math.max(0, Math.round((step / total) * 100)));
}

export function WorkCard({ step, total, image = 0, images = 0 }: WorkCardProps) {
  const { t } = useTranslation();
  const percent = workPercent(step, total);
  return (
    <div className="absolute inset-0 z-20 flex items-center justify-center bg-black/45 p-6">
      <div
        role="status"
        className="w-80 max-w-full rounded-2xl bg-zinc-950/90 px-6 py-5 text-center shadow-xl"
      >
        <p className="text-sm text-zinc-300">{t("generation.working")}</p>
        <p className="mt-2 text-3xl font-medium text-white">{percent}%</p>
        <div className="mt-4 h-2 overflow-hidden rounded-full bg-zinc-700">
          <div className="h-full rounded-full bg-navy-400" style={{ width: `${percent}%` }} />
        </div>
        {images > 1 ? (
          <p className="mt-3 text-xs text-zinc-400">{t("generation.image", { image, images })}</p>
        ) : null}
      </div>
    </div>
  );
}
