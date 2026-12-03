import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { useCfgFamily } from "../../lib/cfgFamily";
import {
  clampItemCount,
  type FlowItem,
  type FlowOverrides,
  type MeshMode,
  meshForOutput,
  needsAllConfirmation,
  outputOf,
  resolveItem,
} from "../../lib/flow";
import { inheritLoras, type LoraPick } from "../../lib/lora";
import { extraNegative } from "../../lib/templatePrompt";
import type { PromptTemplate } from "../../native/templates";
import { Button } from "../ui/button";
import { Select } from "../ui/select";
import { CfgField } from "./CfgField";
import { LoraFields, type LoraOption } from "./LoraFields";
import { ASPECTS, type AspectRatio, frameSize } from "./PromptPanel";
import { PromptTemplateSelect } from "./PromptTemplateSelect";

type PanelModel = { id: string; name: string };

type FlowItemCardProps = {
  item: FlowItem;
  index: number;
  total: number;
  templates: PromptTemplate[];
  imageModels: PanelModel[];
  meshModels: PanelModel[];
  loraOptionsFor: (modelId: string) => readonly LoraOption[];
  flowLoras: readonly LoraPick[];
  onChange: (item: FlowItem) => void;
  onMove: (from: number, to: number) => void;
  onRemove: () => void;
};

const fieldClass =
  "w-full rounded-lg border border-zinc-300 bg-transparent px-3 py-2 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-transparent dark:text-zinc-100";

const HORIZONTAL = new Set(["4:3", "3:2", "16:9", "21:9"]);

const RESOLUTION_OPTIONS = [
  { value: "512", label: "512" },
  { value: "768", label: "768" },
  { value: "1024", label: "1024" },
];

export function FlowItemCard({
  item,
  index,
  total,
  templates,
  imageModels,
  meshModels,
  loraOptionsFor,
  flowLoras,
  onChange,
  onMove,
  onRemove,
}: FlowItemCardProps) {
  const { t } = useTranslation();
  const [confirmAll, setConfirmAll] = useState(false);
  const template = templates.find((entry) => entry.id === item.templateId) ?? null;
  const resolved = resolveItem(item, template);
  const mode = outputOf(item.mesh);
  const aspect = isAspect(resolved.aspect) ? resolved.aspect : "1:1";
  const size = frameSize(resolved.resolution, aspect);

  function patch(overrides: FlowOverrides) {
    onChange({ ...item, overrides });
  }

  function pickOutput(next: "2d" | "3d") {
    const mesh = meshForOutput(next, item.count);
    if (needsAllConfirmation(item.count, mesh)) {
      setConfirmAll(true);
      return;
    }
    setConfirmAll(false);
    onChange({ ...item, mesh });
  }

  function pickMesh(mesh: MeshMode) {
    if (needsAllConfirmation(item.count, mesh)) {
      setConfirmAll(true);
      return;
    }
    setConfirmAll(false);
    onChange({ ...item, mesh });
  }

  return (
    <article className="flex flex-col gap-3 rounded-md border border-zinc-200 p-3 dark:border-zinc-800">
      <header className="flex flex-wrap items-center gap-2">
        <h3 className="flex-1 text-sm font-medium">{t("flows.item", { index: index + 1 })}</h3>
        <Button variant="ghost" disabled={index === 0} onClick={() => onMove(index, index - 1)}>
          {t("flows.moveUp")}
        </Button>
        <Button
          variant="ghost"
          disabled={index >= total - 1}
          onClick={() => onMove(index, index + 1)}
        >
          {t("flows.moveDown")}
        </Button>
        <Button variant="ghost" onClick={onRemove}>
          {t("flows.removeItem")}
        </Button>
      </header>
      <Field label={t("flows.prompt")}>
        <textarea
          aria-label={t("flows.prompt")}
          className={`${fieldClass} min-h-16`}
          value={item.prompt}
          onChange={(event) => onChange({ ...item, prompt: event.target.value })}
        />
      </Field>
      {resolved.prompt === "" || resolved.prompt === item.prompt ? null : (
        <p className="text-sm text-zinc-600 dark:text-zinc-300">
          <span className="font-medium">{t("templates.final")}: </span>
          {resolved.prompt}
        </p>
      )}
      <PromptTemplateSelect
        templates={templates}
        templateId={item.templateId ?? ""}
        prompt={item.prompt}
        negativePrompt={item.overrides.negative ?? ""}
        showPreview={false}
        onChange={(id) => onChange({ ...item, templateId: id === "" ? null : id })}
      />
      <Field label={t("panel.negative")}>
        <textarea
          aria-label={t("panel.negative")}
          className={`${fieldClass} min-h-12`}
          value={resolved.negative}
          onChange={(event) =>
            patch({
              ...item.overrides,
              negative: extraNegative(template?.negative ?? "", event.target.value),
            })
          }
        />
      </Field>
      <fieldset className="flex flex-col gap-1">
        <legend className="text-sm font-medium">{t("panel.output")}</legend>
        <div className="flex flex-wrap gap-4 text-sm">
          <label className="flex items-center gap-1.5">
            <input
              type="radio"
              name={`output-${item.id}`}
              checked={mode === "2d"}
              onChange={() => pickOutput("2d")}
            />
            {t("panel.output2d")}
          </label>
          <label className="flex items-center gap-1.5">
            <input
              type="radio"
              name={`output-${item.id}`}
              checked={mode === "3d"}
              onChange={() => pickOutput("3d")}
            />
            {t("panel.output3d")}
          </label>
        </div>
      </fieldset>
      <LoraFields
        options={loraOptionsFor(resolved.model2d)}
        value={inheritLoras(item.overrides.loras, flowLoras)}
        inherited={item.overrides.loras === undefined}
        onChange={(loras) => patch({ ...item.overrides, loras })}
        onInherit={() => {
          const next = { ...item.overrides };
          delete next.loras;
          patch(next);
        }}
      />
      {mode === "2d" ? (
        <ImageFields
          item={item}
          resolved={resolved}
          imageModels={imageModels}
          size={size}
          onItemChange={onChange}
          onOverrides={patch}
        />
      ) : (
        <MeshFields
          item={item}
          resolved={resolved}
          meshModels={meshModels}
          onMesh={pickMesh}
          onOverrides={patch}
        />
      )}
      {confirmAll ? (
        <div className="flex flex-col gap-2 rounded-md bg-zinc-100 p-3 dark:bg-zinc-900">
          <p role="status">{t("flows.confirmAllBody", { count: item.count })}</p>
          <div className="flex gap-2">
            <Button
              onClick={() => {
                setConfirmAll(false);
                onChange({ ...item, mesh: "all" });
              }}
            >
              {t("flows.confirmAll")}
            </Button>
            <Button variant="ghost" onClick={() => setConfirmAll(false)}>
              {t("flows.cancel")}
            </Button>
          </div>
        </div>
      ) : null}
    </article>
  );
}

function ImageFields({
  item,
  resolved,
  imageModels,
  size,
  onItemChange,
  onOverrides,
}: {
  item: FlowItem;
  resolved: ReturnType<typeof resolveItem>;
  imageModels: PanelModel[];
  size: { width: number; height: number };
  onItemChange: (item: FlowItem) => void;
  onOverrides: (overrides: FlowOverrides) => void;
}) {
  const { t } = useTranslation();
  const overrides = item.overrides;
  const cfgFamily = useCfgFamily(resolved.model2d);
  return (
    <>
      <Field label={t("panel.count")}>
        <input
          type="number"
          min={1}
          max={64}
          aria-label={t("panel.count")}
          className={fieldClass}
          value={item.count}
          onChange={(event) =>
            onItemChange({ ...item, count: clampItemCount(Number(event.target.value)) })
          }
        />
      </Field>
      <ModelSelect
        label={t("panel.model")}
        models={imageModels}
        value={resolved.model2d}
        onChange={(model2d) => onOverrides({ ...overrides, model2d })}
      />
      <Field label={t("panel.resolution")}>
        <Select
          aria-label={t("panel.resolution")}
          value={String(resolved.resolution)}
          options={RESOLUTION_OPTIONS}
          onChange={(resolution) => onOverrides({ ...overrides, resolution: Number(resolution) })}
        />
      </Field>
      <Field label={t("panel.aspect")}>
        <Select
          aria-label={t("panel.aspect")}
          value={resolved.aspect}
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
          onChange={(aspect) => onOverrides({ ...overrides, aspect })}
        />
        <span className="text-xs text-zinc-500">
          {t("panel.size", { width: size.width, height: size.height })}
        </span>
      </Field>
      <Field label={t("panel.steps")}>
        <input
          type="number"
          min={1}
          max={500}
          aria-label={t("panel.steps")}
          className={fieldClass}
          value={resolved.steps}
          onChange={(event) => onOverrides({ ...overrides, steps: Number(event.target.value) })}
        />
      </Field>
      <Field label={t("panel.cfg")}>
        <CfgField
          family={cfgFamily}
          value={resolved.cfg}
          className={fieldClass}
          aria-label={t("panel.cfg")}
          onChange={(cfg) => onOverrides({ ...overrides, cfg })}
        />
      </Field>
    </>
  );
}

function MeshFields({
  item,
  resolved,
  meshModels,
  onMesh,
  onOverrides,
}: {
  item: FlowItem;
  resolved: ReturnType<typeof resolveItem>;
  meshModels: PanelModel[];
  onMesh: (mesh: MeshMode) => void;
  onOverrides: (overrides: FlowOverrides) => void;
}) {
  const { t } = useTranslation();
  return (
    <>
      <ModelSelect
        label={t("templates.model3d")}
        models={meshModels}
        value={resolved.model3d}
        onChange={(model3d) => onOverrides({ ...item.overrides, model3d })}
      />
      <fieldset className="flex flex-col gap-1">
        <legend className="text-sm font-medium">{t("flows.meshLabel")}</legend>
        <div className="flex flex-wrap gap-4 text-sm">
          <label className="flex items-center gap-1.5">
            <input
              type="radio"
              name={`mesh-${item.id}`}
              checked={item.mesh === "all"}
              onChange={() => onMesh("all")}
            />
            {t("flows.mesh.all")}
          </label>
          <label className="flex items-center gap-1.5">
            <input
              type="radio"
              name={`mesh-${item.id}`}
              checked={item.mesh === "later"}
              onChange={() => onMesh("later")}
            />
            {t("flows.mesh.later")}
          </label>
        </div>
      </fieldset>
    </>
  );
}

function ModelSelect({
  label,
  models,
  value,
  onChange,
}: {
  label: string;
  models: PanelModel[];
  value: string;
  onChange: (id: string) => void;
}) {
  const { t } = useTranslation();
  return (
    <Field label={label}>
      <Select
        aria-label={label}
        disabled={models.length === 0}
        value={models.some((model) => model.id === value) ? value : ""}
        options={
          models.length === 0
            ? [{ value: "", label: t("panel.noModel") }]
            : models.map((model) => ({ value: model.id, label: model.name }))
        }
        onChange={onChange}
      />
    </Field>
  );
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1 text-sm font-medium">
      {label}
      {children}
    </div>
  );
}

function isAspect(value: string): value is AspectRatio {
  return (ASPECTS as readonly string[]).includes(value);
}
