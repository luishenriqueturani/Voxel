import * as Popover from "@radix-ui/react-popover";
import { Settings } from "lucide-react";
import { type DragEvent, useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useCfgFamily } from "../../lib/cfgFamily";
import type { EditMode, UpscaleScale, UpscaleStyle } from "../../lib/edit";
import type { LoraPick } from "../../lib/lora";
import { imagePaths } from "../../lib/mesh";
import type { MeshOrigin } from "../../lib/meshViews";
import type { GenerationParams, OutputMode, PanelModel } from "../../lib/promptParams";
import type { PromptEntry } from "../../native/history";
import { Button } from "../ui/button";
import { ChoiceBlock, ChoiceGroup } from "../ui/choice";
import { Select } from "../ui/select";
import { EditControls, editReady } from "./EditControls";
import { LoraFields, type LoraOption } from "./LoraFields";
import { MeshOptimizeFields } from "./MeshOptimizeFields";
import { fieldClass, ModelSettings } from "./PromptSettings";
import { RecentPrompts } from "./RecentPrompts";

export type { AspectRatio, GenerationParams, OutputMode, PanelModel } from "../../lib/promptParams";
export { ASPECTS, frameSize, snapSide } from "../../lib/promptParams";

type PromptPanelProps = {
  prompt: string;
  onPromptChange: (value: string) => void;
  negativePrompt: string;
  onNegativePromptChange: (value: string) => void;
  models: PanelModel[];
  modelId: string;
  onModelChange: (id: string) => void;
  params: GenerationParams;
  onParamsChange: (params: GenerationParams) => void;
  outputMode: OutputMode;
  onOutputModeChange: (mode: OutputMode) => void;
  meshOrigin?: MeshOrigin;
  onMeshOriginChange?: (origin: MeshOrigin) => void;
  hasMeshViews?: boolean;
  generating: boolean;
  locked?: boolean;
  historyRevision?: number;
  pendingPrompt?: string | null;
  onHistoryError?: (error: unknown) => void;
  onRestore?: (entry: PromptEntry) => void;
  editMode?: EditMode;
  onEditModeChange?: (mode: EditMode) => void;
  strength?: number;
  onStrengthChange?: (value: number) => void;
  instruction?: string;
  onInstructionChange?: (value: string) => void;
  hasSource?: boolean;
  hasMask?: boolean;
  referencePath?: string | null;
  onPickReference?: () => void;
  onClearReference?: () => void;
  upscaleStyle?: UpscaleStyle;
  onUpscaleStyleChange?: (style: UpscaleStyle) => void;
  upscaleScale?: UpscaleScale;
  onUpscaleScaleChange?: (scale: UpscaleScale) => void;
  upscaleFolder?: string | null;
  onPickFolder?: () => void;
  onClearFolder?: () => void;
  onPickSource?: () => void;
  onOpenNewImage?: () => void;
  upscaleDest?: string | null;
  onPickDest?: () => void;
  onClearDest?: () => void;
  defaultDest?: string | null;
  onGenerate: () => void;
  onEditPreset?: () => void;
  onCancel?: () => void;
  onImageDrop?: (paths: string[]) => void;
  loraOptions?: readonly LoraOption[];
  loras?: readonly LoraPick[];
  onLorasChange?: (value: LoraPick[]) => void;
};

function ignoreHistoryError(_error: unknown) {
  return undefined;
}

function ignoreRestore(_entry: PromptEntry) {
  return undefined;
}

function ignoreMode(_mode: EditMode) {
  return undefined;
}

function ignoreStrength(_value: number) {
  return undefined;
}

function ignoreInstruction(_value: string) {
  return undefined;
}

function ignoreCancel() {
  return undefined;
}

function ignorePreset() {
  return undefined;
}

function ignoreLoras(_value: LoraPick[]) {
  return undefined;
}

function ignoreReference() {
  return undefined;
}

function ignoreOrigin(_origin: MeshOrigin) {
  return undefined;
}

export function PromptPanel({
  prompt,
  onPromptChange,
  negativePrompt,
  onNegativePromptChange,
  models,
  modelId,
  onModelChange,
  params,
  onParamsChange,
  outputMode,
  onOutputModeChange,
  meshOrigin = "text",
  onMeshOriginChange = ignoreOrigin,
  hasMeshViews = false,
  generating,
  locked = false,
  historyRevision = 0,
  pendingPrompt = null,
  onHistoryError = ignoreHistoryError,
  onRestore = ignoreRestore,
  editMode = "new",
  onEditModeChange = ignoreMode,
  strength = 0.75,
  onStrengthChange = ignoreStrength,
  instruction = "",
  onInstructionChange = ignoreInstruction,
  hasSource = false,
  hasMask = false,
  referencePath = null,
  onPickReference = ignoreReference,
  onClearReference = ignoreReference,
  upscaleStyle = "photo",
  onUpscaleStyleChange,
  upscaleScale = 4,
  onUpscaleScaleChange,
  upscaleFolder = null,
  onPickFolder = ignoreReference,
  onClearFolder = ignoreReference,
  onPickSource = ignoreReference,
  onOpenNewImage = ignoreReference,
  upscaleDest = null,
  onPickDest = ignoreReference,
  onClearDest = ignoreReference,
  defaultDest = null,
  onGenerate,
  onEditPreset = ignorePreset,
  onCancel = ignoreCancel,
  onImageDrop,
  loraOptions = [],
  loras = [],
  onLorasChange = ignoreLoras,
}: PromptPanelProps) {
  const cfgFamily = useCfgFamily(modelId);
  const { t } = useTranslation();
  const promptRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    promptRef.current?.focus();
  }, []);

  function dropImage(event: DragEvent<HTMLDivElement>) {
    if (!onImageDrop) {
      return;
    }
    event.preventDefault();
    const images = imagePaths(event.dataTransfer.getData("text/plain").split(/\s+/));
    if (images.length > 0) {
      onImageDrop(images);
    }
  }

  const waitingViews = outputMode === "3d" && meshOrigin === "images";
  const generateBlocked =
    locked ||
    (outputMode === "3d"
      ? waitingViews && !hasMeshViews
      : !editReady(editMode, hasSource, hasMask, referencePath !== null, upscaleFolder !== null));

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: soltar arquivo não é um controle clicável
    <div
      className="flex min-h-min min-w-0 flex-1 flex-col gap-3 p-3"
      onDragOver={(event) => {
        if (onImageDrop) {
          event.preventDefault();
        }
      }}
      onDrop={dropImage}
    >
      <div className="flex shrink-0 flex-col gap-3">
        <label className="flex flex-col gap-1 text-sm font-medium">
          {t("panel.prompt")}
          <textarea
            id="prompt"
            ref={promptRef}
            value={prompt}
            onChange={(event) => onPromptChange(event.target.value)}
            className={`${fieldClass} min-h-28 resize-y`}
          />
        </label>

        <details className="text-sm">
          <summary className="cursor-pointer font-medium">{t("panel.negative")}</summary>
          <textarea
            aria-label={t("panel.negative")}
            value={negativePrompt}
            onChange={(event) => onNegativePromptChange(event.target.value)}
            className={`${fieldClass} mt-1 min-h-16 resize-y`}
          />
        </details>

        <ChoiceGroup legend={t("panel.output")}>
          <ChoiceBlock
            name="output"
            value="2d"
            checked={outputMode === "2d"}
            label={t("panel.output2d")}
            description={t("panel.output2dTip")}
            onChange={onOutputModeChange}
          />
          <ChoiceBlock
            name="output"
            value="3d"
            checked={outputMode === "3d"}
            label={t("panel.output3d")}
            description={t("panel.output3dTip")}
            onChange={onOutputModeChange}
          />
        </ChoiceGroup>

        {outputMode === "3d" ? (
          <>
            <ChoiceGroup legend={t("panel.origin")}>
              <ChoiceBlock
                name="mesh-origin"
                value="text"
                checked={meshOrigin === "text"}
                label={t("panel.originText")}
                description={t("panel.originTextTip")}
                onChange={onMeshOriginChange}
              />
              <ChoiceBlock
                name="mesh-origin"
                value="images"
                checked={meshOrigin === "images"}
                label={t("panel.originImages")}
                description={t("panel.originImagesTip")}
                onChange={onMeshOriginChange}
              />
            </ChoiceGroup>
            <p className="text-xs text-zinc-500">
              {meshOrigin === "images" ? t("panel.originImagesHint") : t("panel.originTextHint")}
            </p>
            <p className="text-xs text-zinc-500">{t("panel.dropImage")}</p>
          </>
        ) : null}

        <div className="flex items-end gap-2">
          <span className="flex min-w-0 flex-1 flex-col gap-1 text-sm font-medium">
            {t("panel.model")}
            <Select
              disabled={models.length === 0}
              aria-label={t("panel.model")}
              value={models.some((model) => model.id === modelId) ? modelId : ""}
              options={
                models.length === 0
                  ? [{ value: "", label: t("panel.noModel") }]
                  : models.map((model) => ({ value: model.id, label: model.name }))
              }
              onChange={onModelChange}
            />
          </span>
          <Button
            variant="ghost"
            className="px-2"
            aria-label={t("panel.preset")}
            disabled={models.length === 0}
            onClick={onEditPreset}
          >
            {t("panel.preset")}
          </Button>
          <Popover.Root>
            <Popover.Trigger asChild>
              <Button variant="ghost" aria-label={t("panel.modelSettings")} className="px-2">
                <Settings aria-hidden="true" size={18} />
              </Button>
            </Popover.Trigger>
            <Popover.Portal>
              <Popover.Content
                side="right"
                align="start"
                sideOffset={8}
                className="z-10 w-64 rounded-md border border-zinc-300 bg-white p-3 shadow-md dark:border-zinc-700 dark:bg-zinc-900"
                onInteractOutside={(event) => {
                  if (
                    event.target instanceof Element &&
                    event.target.closest("[data-voxel-select]")
                  ) {
                    event.preventDefault();
                  }
                }}
              >
                <ModelSettings params={params} onChange={onParamsChange} family={cfgFamily} />
                {outputMode === "3d" ? (
                  <MeshOptimizeFields params={params} onChange={onParamsChange} />
                ) : null}
              </Popover.Content>
            </Popover.Portal>
          </Popover.Root>
        </div>

        {outputMode === "2d" ? (
          <LoraFields options={loraOptions} value={loras} onChange={onLorasChange} />
        ) : null}

        {outputMode === "2d" ? (
          <EditControls
            mode={editMode}
            onModeChange={onEditModeChange}
            strength={strength}
            onStrengthChange={onStrengthChange}
            instruction={instruction}
            onInstructionChange={onInstructionChange}
            hasSource={hasSource}
            hasMask={hasMask}
            referencePath={referencePath}
            onPickReference={onPickReference}
            onClearReference={onClearReference}
            upscaleStyle={upscaleStyle}
            onUpscaleStyleChange={onUpscaleStyleChange}
            upscaleScale={upscaleScale}
            onUpscaleScaleChange={onUpscaleScaleChange}
            upscaleFolder={upscaleFolder}
            onPickFolder={onPickFolder}
            onClearFolder={onClearFolder}
            onPickSource={onPickSource}
            onOpenNewImage={onOpenNewImage}
            upscaleDest={upscaleDest}
            onPickDest={onPickDest}
            onClearDest={onClearDest}
            defaultDest={defaultDest}
          />
        ) : null}

        <Button
          className="w-full"
          disabled={!generating && generateBlocked}
          aria-busy={generating || locked}
          onClick={generating ? onCancel : onGenerate}
        >
          {generating
            ? t("panel.cancel")
            : waitingViews
              ? t("panel.chooseViews")
              : editMode === "upscale"
                ? t("edit.upscale")
                : t("panel.generate")}
        </Button>
      </div>

      <RecentPrompts
        key={historyRevision}
        pending={pendingPrompt}
        count={params.count}
        onPromptChange={onPromptChange}
        onNegativePromptChange={onNegativePromptChange}
        onModelChange={onModelChange}
        onParamsChange={onParamsChange}
        onError={onHistoryError}
        onRestore={onRestore}
      />
    </div>
  );
}
