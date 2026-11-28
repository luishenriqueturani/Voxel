import { type PointerEvent as ReactPointerEvent, useState } from "react";
import { useTranslation } from "react-i18next";

type CompareSplitProps = {
  before: string;
  after: string;
  transform: string;
};

export function splitFromPointer(clientX: number, left: number, width: number): number {
  if (width <= 0) {
    return 50;
  }
  return Math.min(100, Math.max(0, ((clientX - left) / width) * 100));
}

export function CompareSplit({ before, after, transform }: CompareSplitProps) {
  const { t } = useTranslation();
  const [split, setSplit] = useState(50);
  const imageClass =
    "pointer-events-none absolute inset-0 h-full w-full object-contain select-none";

  function move(event: ReactPointerEvent<HTMLDivElement>) {
    const rect = event.currentTarget.getBoundingClientRect();
    setSplit(splitFromPointer(event.clientX, rect.left, rect.width));
  }

  return (
    <div
      data-testid="compare-split"
      className="absolute inset-0"
      onPointerDown={(event) => {
        if (event.button !== 0) {
          return;
        }
        event.currentTarget.setPointerCapture?.(event.pointerId);
        move(event);
      }}
      onPointerMove={(event) => {
        if (event.currentTarget.hasPointerCapture?.(event.pointerId)) {
          move(event);
        }
      }}
    >
      <img
        alt={t("viewer.compareAfter")}
        className={imageClass}
        draggable={false}
        src={after}
        style={{ transform }}
      />
      <img
        alt={t("viewer.compareBefore")}
        className={imageClass}
        draggable={false}
        src={before}
        style={{ transform, clipPath: `inset(0 ${100 - split}% 0 0)` }}
      />
      <div
        role="slider"
        tabIndex={0}
        aria-label={t("viewer.compareSplit")}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(split)}
        className="absolute inset-y-0 z-10 w-4 -translate-x-1/2 cursor-ew-resize"
        style={{ left: `${split}%` }}
        onKeyDown={(event) => {
          if (event.key === "ArrowLeft") {
            setSplit((current) => Math.max(0, current - 2));
          }
          if (event.key === "ArrowRight") {
            setSplit((current) => Math.min(100, current + 2));
          }
        }}
      >
        <div className="absolute inset-y-0 left-1/2 w-px -translate-x-1/2 bg-white shadow" />
        <div className="absolute top-1/2 left-1/2 size-8 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white bg-black/55" />
      </div>
      <p className="pointer-events-none absolute top-3 left-3 z-10 rounded bg-black/60 px-2 py-1 text-xs text-white">
        {t("viewer.compareBefore")}
      </p>
      <p className="pointer-events-none absolute top-3 right-3 z-10 rounded bg-black/60 px-2 py-1 text-xs text-white">
        {t("viewer.compareAfter")}
      </p>
    </div>
  );
}
