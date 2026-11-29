import { Info } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { cfgRange } from "../../lib/cfgRange";
import {
  ASPECTS,
  type AspectRatio,
  frameSize,
  type GenerationParams,
} from "../../lib/promptParams";
import { Select } from "../ui/select";
import { CfgField } from "./CfgField";

const HORIZONTAL = new Set(["4:3", "3:2", "16:9", "21:9"]);

const RESOLUTION_OPTIONS = [
  { value: "512", label: "512" },
  { value: "768", label: "768" },
  { value: "1024", label: "1024" },
];

export const fieldClass =
  "w-full rounded-lg border border-zinc-300 bg-transparent px-3 py-2 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-transparent dark:text-zinc-100";

function withShape(
  params: GenerationParams,
  resolution: number,
  aspect: AspectRatio,
): GenerationParams {
  return { ...params, resolution, aspect, ...frameSize(resolution, aspect) };
}

export function ModelSettings({
  params,
  onChange,
  family = null,
}: {
  params: GenerationParams;
  onChange: (params: GenerationParams) => void;
  family?: string | null;
}) {
  const { t } = useTranslation();
  const set = (patch: Partial<GenerationParams>) => onChange({ ...params, ...patch });
  const [pinned, setPinned] = useState<string | null>(null);
  const cfg = cfgRange(family);

  function toggleHint(id: string) {
    setPinned((current) => (current === id ? null : id));
  }

  return (
    <div className="flex flex-col gap-2 text-sm">
      <SettingField
        id="generation-resolution"
        label={t("panel.resolution")}
        hint={t("panel.hint.resolution")}
        pinned={pinned === "resolution"}
        onToggle={() => toggleHint("resolution")}
      >
        <Select
          id="generation-resolution"
          aria-label={t("panel.resolution")}
          value={String(params.resolution)}
          options={RESOLUTION_OPTIONS}
          onChange={(resolution) => onChange(withShape(params, Number(resolution), params.aspect))}
        />
      </SettingField>
      <SettingField
        id="generation-aspect"
        label={t("panel.aspect")}
        hint={t("panel.hint.aspect")}
        pinned={pinned === "aspect"}
        onToggle={() => toggleHint("aspect")}
      >
        <Select
          id="generation-aspect"
          aria-label={t("panel.aspect")}
          value={params.aspect}
          options={ASPECTS.map((aspect) => ({
            value: aspect,
            label: aspect,
            group:
              aspect === "1:1"
                ? undefined
                : HORIZONTAL.has(aspect)
                  ? t("panel.aspectHorizontal")
                  : t("panel.aspectVertical"),
          }))}
          onChange={(aspect) =>
            onChange(withShape(params, params.resolution, aspect as AspectRatio))
          }
        />
        <span className="text-zinc-500">
          {t("panel.size", { width: params.width, height: params.height })}
        </span>
      </SettingField>
      <SettingField
        id="generation-steps"
        label={t("panel.steps")}
        hint={t("panel.hint.steps")}
        pinned={pinned === "steps"}
        onToggle={() => toggleHint("steps")}
      >
        <input
          id="generation-steps"
          type="number"
          value={params.steps}
          min={1}
          max={500}
          className={fieldClass}
          onChange={(event) => set({ steps: Number(event.target.value) })}
        />
      </SettingField>
      <SettingField
        id="generation-cfg"
        label={t("panel.cfg")}
        hint={t("panel.hint.cfg", { min: cfg.min, max: cfg.max })}
        pinned={pinned === "cfg"}
        onToggle={() => toggleHint("cfg")}
      >
        <CfgField
          id="generation-cfg"
          family={family}
          value={params.cfg}
          className={fieldClass}
          onChange={(value) => set({ cfg: value })}
        />
      </SettingField>
      <SettingField
        id="generation-seed"
        label={t("panel.seed")}
        hint={t("panel.hint.seed")}
        pinned={pinned === "seed"}
        onToggle={() => toggleHint("seed")}
      >
        <input
          id="generation-seed"
          type="number"
          value={params.seed}
          className={fieldClass}
          onChange={(event) => set({ seed: event.target.value })}
        />
      </SettingField>
      <SettingField
        id="generation-count"
        label={t("panel.count")}
        hint={t("panel.hint.count")}
        pinned={pinned === "count"}
        onToggle={() => toggleHint("count")}
      >
        <input
          id="generation-count"
          type="number"
          value={params.count}
          min={1}
          className={fieldClass}
          onChange={(event) => set({ count: Number(event.target.value) })}
        />
      </SettingField>
    </div>
  );
}

function SettingField({
  id,
  label,
  hint,
  pinned,
  onToggle,
  children,
}: {
  id: string;
  label: string;
  hint: string;
  pinned: boolean;
  onToggle: () => void;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const tipClass = pinned ? "visible" : "invisible group-hover:visible group-focus-within:visible";

  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-1">
        <label htmlFor={id}>{label}</label>
        <span className="group relative inline-flex">
          <button
            type="button"
            className="inline-flex rounded-full text-zinc-500 hover:text-zinc-800 dark:hover:text-zinc-200"
            aria-label={t("panel.about", { name: label })}
            aria-expanded={pinned}
            onClick={onToggle}
          >
            <Info aria-hidden="true" size={14} />
          </button>
          <span
            role="tooltip"
            className={`absolute top-full left-0 z-20 w-52 pt-1 text-xs font-normal text-zinc-700 dark:text-zinc-200 ${tipClass}`}
          >
            <span className="block rounded-md border border-zinc-300 bg-white p-2 shadow-md dark:border-zinc-600 dark:bg-zinc-950">
              {hint}
            </span>
          </span>
        </span>
      </div>
      {children}
    </div>
  );
}
