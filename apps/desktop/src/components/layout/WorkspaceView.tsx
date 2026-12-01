import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { MeshPaths } from "../../hooks/useGenerationRequest";
import type { EditMode, EditPayload, UpscaleScale, UpscaleStyle } from "../../lib/edit";
import type { LoraPick } from "../../lib/lora";
import type { MeshOrigin, MeshPick, MeshView } from "../../lib/meshViews";
import {
  explicitBackend,
  isImageBackend,
  isModelFamily,
  type ModelPreset,
  onPresetRequest,
  type PresetAsk,
  presetFor,
  queuePreset,
  savePreset,
} from "../../lib/modelPreset";
import { pickReferenceImage } from "../../native/background";
import type { ImageVersion } from "../../native/generation";
import { inspectGeneration } from "../../native/generation";
import type { GalleryItem, PromptEntry } from "../../native/history";
import { pickMeshImages } from "../../native/mesh";
import { loadStoredSettings } from "../../native/settings";
import type { PromptTemplate } from "../../native/templates";
import {
  defaultUpscaleDest,
  pickUpscaleDest,
  pickUpscaleFolder,
  resolvedUpscaleDest,
  shouldAskUpscaleDest,
} from "../../native/upscale";
import { BrandMark } from "../ui/BrandMark";
import { Button } from "../ui/button";
import { GalleryView } from "./GalleryView";
import { ImageViewer } from "./ImageViewer";
import type { LoraOption } from "./LoraFields";
import { MaskEditor } from "./MaskEditor";
import { MeshViewPicker } from "./MeshViewPicker";
import { ModelPresetDialog } from "./ModelPresetDialog";
import { type GenerationParams, type OutputMode, PromptPanel } from "./PromptPanel";
import { PromptTemplateSelect } from "./PromptTemplateSelect";

type WorkspaceModel = { id: string; name: string };

type WorkspaceViewProps = {
  prompt: string;
  onPromptChange: (value: string) => void;
  negativePrompt: string;
  onNegativePromptChange: (value: string) => void;
  templates?: PromptTemplate[];
  templateId?: string;
  onTemplateChange?: (id: string) => void;
  models: WorkspaceModel[];
  modelId: string;
  onModelChange: (id: string) => void;
  params: GenerationParams;
  onParamsChange: (params: GenerationParams) => void;
  imageBackend?: string;
  onImageBackendChange?: (backend: string) => void;
  outputMode: OutputMode;
  onOutputModeChange: (mode: OutputMode) => void;
  meshOrigin?: MeshOrigin;
  onMeshOriginChange?: (origin: MeshOrigin) => void;
  hasMeshViews?: boolean;
  meshPick?: MeshPick | null;
  onConfirmMesh?: (views: MeshView[], primaryPath: string) => void;
  onCancelMesh?: () => void;
  onAddMeshPaths?: (paths: string[]) => void;
  onAddCurrentViews?: () => void;
  canAddCurrent?: boolean;
  generating: boolean;
  locked: boolean;
  onGenerate: () => void;
  onCancel?: () => void;
  sourcePath: string | null;
  editRef: { current: EditPayload };
  historyRevision: number;
  pendingPrompt?: string | null;
  gallerySignal: number;
  viewerSignal: number;
  onHistoryError: (error: unknown) => void;
  onRestoreHistory: (entry: PromptEntry) => void;
  onOpenGeneration: (item: GalleryItem) => void;
  shown: string | null;
  step: number;
  total: number;
  phase?: string | null;
  image?: number;
  images?: number;
  canSave: boolean;
  canRegenerate: boolean;
  canRemove: boolean;
  removing: boolean;
  transparent: boolean;
  index: number;
  count: number;
  onPrevious: () => void;
  onNext: () => void;
  onSave: () => void;
  onCopy: () => void;
  onRegenerate: () => void;
  onRemoveBackground: () => void;
  onSendTo3d?: () => void;
  onImageDrop?: (paths: string[]) => void;
  onOpenImage?: () => void;
  meshFiles?: MeshPaths | null;
  canUndoEdit?: boolean;
  onUndoEdit?: () => void;
  versions?: ImageVersion[];
  versionIndex?: number;
  onSelectVersion?: (index: number) => void;
  previousSrc?: string | null;
  loraOptions?: readonly LoraOption[];
  loras?: readonly LoraPick[];
  onLorasChange?: (value: LoraPick[]) => void;
};

export function WorkspaceView({
  prompt,
  onPromptChange,
  negativePrompt,
  onNegativePromptChange,
  templates = [],
  templateId = "",
  onTemplateChange = (_id: string) => undefined,
  models,
  modelId,
  onModelChange,
  params,
  onParamsChange,
  imageBackend = "vulkan",
  onImageBackendChange,
  outputMode,
  onOutputModeChange,
  meshOrigin = "text",
  onMeshOriginChange = (_origin: MeshOrigin) => undefined,
  hasMeshViews = false,
  meshPick = null,
  onConfirmMesh = (_views: MeshView[], _primaryPath: string) => undefined,
  onCancelMesh = () => undefined,
  onAddMeshPaths = (_paths: string[]) => undefined,
  onAddCurrentViews = () => undefined,
  canAddCurrent = false,
  generating,
  locked,
  onGenerate,
  onCancel,
  sourcePath,
  editRef,
  historyRevision,
  pendingPrompt = null,
  gallerySignal,
  viewerSignal,
  onHistoryError,
  onRestoreHistory,
  onOpenGeneration,
  shown,
  step,
  total,
  phase = null,
  image = 0,
  images = 0,
  canSave,
  canRegenerate,
  canRemove,
  removing,
  transparent,
  index,
  count,
  onPrevious,
  onNext,
  onSave,
  onCopy,
  onRegenerate,
  onRemoveBackground,
  onSendTo3d,
  onImageDrop,
  onOpenImage = () => undefined,
  meshFiles = null,
  canUndoEdit = false,
  onUndoEdit,
  versions,
  versionIndex = 0,
  onSelectVersion,
  previousSrc = null,
  loraOptions = [],
  loras = [],
  onLorasChange = (_value: LoraPick[]) => undefined,
}: WorkspaceViewProps) {
  const { t } = useTranslation();
  const [showGallery, setShowGallery] = useState(false);
  const [editMode, setEditMode] = useState<EditMode>("new");
  const [strength, setStrength] = useState(0.75);
  const [referencePath, setReferencePath] = useState<string | null>(null);
  const [instruction, setInstruction] = useState("");
  const [upscaleStyle, setUpscaleStyle] = useState<UpscaleStyle>("photo");
  const [upscaleScale, setUpscaleScale] = useState<UpscaleScale>(4);
  const [upscaleFolder, setUpscaleFolder] = useState<string | null>(null);
  const [upscaleDest, setUpscaleDest] = useState<string | null>(null);
  const [upscaleDir, setUpscaleDir] = useState<string | null>(null);
  const [maskPng, setMaskPng] = useState<string | null>(null);
  const [mosaic, setMosaic] = useState(false);
  const [presetMode, setPresetMode] = useState<"edit" | "generate" | null>(null);
  const [presetAsk, setPresetAsk] = useState<PresetAsk | null>(null);
  const seenSource = useRef(sourcePath);
  const paintSrcRef = useRef(shown);
  if (seenSource.current !== sourcePath) {
    seenSource.current = sourcePath;
    if (maskPng !== null) {
      setMaskPng(null);
    }
    if (upscaleDest !== null) {
      setUpscaleDest(null);
    }
  }
  if (!generating && shown !== null) {
    paintSrcRef.current = shown;
  }
  useEffect(() => {
    let cancelled = false;
    void loadStoredSettings().then((stored) => {
      if (!cancelled && stored?.upscaleDir) {
        setUpscaleDir(stored.upscaleDir);
      }
    });
    return () => {
      cancelled = true;
    };
  }, []);
  const destSource = upscaleFolder ?? sourcePath;
  const defaultDest =
    destSource === null
      ? null
      : defaultUpscaleDest(destSource, upscaleScale, upscaleFolder !== null, upscaleDir);
  useEffect(() => {
    editRef.current = {
      mode: editMode,
      strength,
      sourcePath,
      referencePath,
      maskPng,
      instruction,
      upscaleStyle,
      upscaleScale,
      upscaleFolder,
      upscaleDest,
    };
  }, [
    editMode,
    editRef,
    instruction,
    maskPng,
    referencePath,
    sourcePath,
    strength,
    upscaleDest,
    upscaleFolder,
    upscaleScale,
    upscaleStyle,
  ]);
  useEffect(() => {
    if (editMode === "tile") {
      setMosaic(true);
    }
  }, [editMode]);
  const inpaintOpen = editMode === "inpaint" && shown !== null && !showGallery;
  const painting = inpaintOpen && !generating;
  useEffect(() => {
    if (gallerySignal > 0) {
      setShowGallery(true);
    }
  }, [gallerySignal]);
  useEffect(() => {
    if (viewerSignal > 0) {
      setShowGallery(false);
    }
  }, [viewerSignal]);
  useEffect(() => {
    if (historyRevision > 0) {
      setShowGallery(false);
    }
  }, [historyRevision]);
  useEffect(
    () =>
      onPresetRequest((hint) => {
        setPresetAsk(hint ?? null);
        setPresetMode("generate");
      }),
    [],
  );
  function startGenerate() {
    if (editMode === "upscale") {
      void confirmUpscaleAndGenerate();
      return;
    }
    if (outputMode !== "3d" && presetFor(modelId) === null) {
      setPresetAsk(null);
      setPresetMode("generate");
      void inspectGeneration(modelId, "", imageBackend)
        .then((check) => {
          if (check?.family !== undefined && check.family !== null && isModelFamily(check.family)) {
            setPresetAsk({ family: check.family, reason: "missing" });
          }
        })
        .catch(() => undefined);
      return;
    }
    onGenerate();
  }
  async function confirmUpscaleAndGenerate() {
    const source = upscaleFolder ?? sourcePath;
    if (source === null) {
      return;
    }
    const folder = upscaleFolder !== null;
    const chosen = shouldAskUpscaleDest(upscaleDest, upscaleDir)
      ? await pickUpscaleDest(
          t("edit.confirmDest"),
          source,
          upscaleScale,
          folder,
          upscaleDest,
          upscaleDir,
        )
      : resolvedUpscaleDest(source, upscaleScale, folder, upscaleDest, upscaleDir);
    if (chosen === null) {
      return;
    }
    setUpscaleDest(chosen);
    editRef.current = { ...editRef.current, upscaleDest: chosen };
    onGenerate();
  }
  function closePreset() {
    setPresetAsk(null);
    setPresetMode(null);
  }
  function commitPreset(preset: ModelPreset) {
    savePreset(modelId, preset);
    onImageBackendChange?.(preset.backend);
    const generate = presetMode === "generate";
    closePreset();
    if (generate) {
      queuePreset(preset);
      onGenerate();
    }
  }
  const storedPreset = presetFor(modelId);
  const currentBackend = isImageBackend(imageBackend) ? imageBackend : "vulkan";
  const askedFamily = presetAsk?.family;
  const presetDraft: ModelPreset = {
    family: askedFamily ?? storedPreset?.family ?? "sd15",
    resolution:
      storedPreset?.resolution ??
      (params.resolution === 768 || params.resolution === 1024 ? params.resolution : 512),
    steps: storedPreset?.steps ?? params.steps,
    cfg: storedPreset?.cfg ?? params.cfg,
    backend: explicitBackend(modelId) ?? currentBackend,
  };
  const presetHint =
    presetAsk?.reason === "mismatch" && askedFamily !== undefined
      ? t("preset.mismatch", {
          family: t(`preset.families.${askedFamily}`),
          preset: t(`preset.families.${storedPreset?.family ?? "sd15"}`),
        })
      : presetAsk?.reason === "missing" && askedFamily !== undefined
        ? t("preset.detected", { family: t(`preset.families.${askedFamily}`) })
        : null;
  return (
    <div className="flex min-h-0 flex-1 overflow-hidden">
      <aside className="flex min-h-0 w-80 min-w-0 shrink-0 flex-col overflow-x-hidden overflow-y-auto border-r border-zinc-200 dark:border-zinc-800">
        <div className="flex shrink-0 items-center px-3 pt-3">
          <BrandMark size={40} withName />
        </div>
        <div className="shrink-0 px-3 pt-3">
          <PromptTemplateSelect
            templates={templates}
            templateId={templateId}
            prompt={prompt}
            negativePrompt={negativePrompt}
            onChange={onTemplateChange}
          />
        </div>
        <PromptPanel
          prompt={prompt}
          onPromptChange={onPromptChange}
          negativePrompt={negativePrompt}
          onNegativePromptChange={onNegativePromptChange}
          models={models}
          modelId={modelId}
          onModelChange={onModelChange}
          loraOptions={loraOptions}
          loras={loras}
          onLorasChange={onLorasChange}
          params={params}
          onParamsChange={onParamsChange}
          outputMode={outputMode}
          onOutputModeChange={onOutputModeChange}
          meshOrigin={meshOrigin}
          onMeshOriginChange={onMeshOriginChange}
          hasMeshViews={hasMeshViews}
          generating={generating}
          locked={locked}
          historyRevision={historyRevision}
          pendingPrompt={pendingPrompt}
          editMode={editMode}
          onEditModeChange={setEditMode}
          strength={strength}
          onStrengthChange={setStrength}
          instruction={instruction}
          onInstructionChange={setInstruction}
          hasSource={sourcePath !== null}
          hasMask={maskPng !== null}
          referencePath={referencePath}
          onPickReference={() => {
            void pickReferenceImage(t("edit.pickReference")).then((path) => {
              if (path !== null) {
                setReferencePath(path);
              }
            });
          }}
          onClearReference={() => setReferencePath(null)}
          upscaleStyle={upscaleStyle}
          onUpscaleStyleChange={setUpscaleStyle}
          upscaleScale={upscaleScale}
          onUpscaleScaleChange={setUpscaleScale}
          upscaleFolder={upscaleFolder}
          onPickFolder={() => {
            void pickUpscaleFolder(t("edit.pickFolder")).then((path) => {
              if (path !== null) {
                setUpscaleFolder(path);
                setUpscaleDest(null);
              }
            });
          }}
          onClearFolder={() => {
            setUpscaleFolder(null);
            setUpscaleDest(null);
          }}
          onPickSource={onOpenImage}
          onOpenNewImage={() => {
            setEditMode("new");
            onOpenImage();
          }}
          upscaleDest={upscaleDest}
          onPickDest={() => {
            const source = upscaleFolder ?? sourcePath;
            if (source === null) {
              return;
            }
            void pickUpscaleDest(
              t("edit.pickDest"),
              source,
              upscaleScale,
              upscaleFolder !== null,
              upscaleDest,
              upscaleDir,
            ).then((path) => {
              if (path !== null) {
                setUpscaleDest(path);
              }
            });
          }}
          onClearDest={() => setUpscaleDest(null)}
          defaultDest={defaultDest}
          onHistoryError={onHistoryError}
          onRestore={(entry) => {
            setShowGallery(false);
            onTemplateChange("");
            onRestoreHistory(entry);
          }}
          onGenerate={startGenerate}
          onEditPreset={() => {
            setPresetAsk(null);
            setPresetMode("edit");
          }}
          onCancel={onCancel}
          onImageDrop={onImageDrop}
        />
      </aside>
      <main aria-label={t("main.label")} className="relative flex min-h-0 flex-1 flex-col">
        <div className="flex justify-end px-4 pt-3">
          <Button variant="ghost" onClick={() => setShowGallery((open) => !open)}>
            {showGallery ? t("gallery.viewer") : t("gallery.title")}
          </Button>
        </div>
        <div
          className={`flex min-h-0 flex-1 overflow-auto p-6 ${showGallery || painting ? "items-stretch" : "items-center justify-center"}`}
        >
          <h1 className="sr-only">Voxel</h1>
          {showGallery ? (
            <GalleryView
              key={historyRevision}
              onError={onHistoryError}
              onOpen={(item) => {
                setShowGallery(false);
                onOpenGeneration(item);
              }}
            />
          ) : (
            <>
              {inpaintOpen && paintSrcRef.current !== null ? (
                <div className={generating ? "hidden" : "flex h-full min-h-0 w-full"}>
                  <MaskEditor
                    src={paintSrcRef.current}
                    mask={maskPng}
                    onMask={setMaskPng}
                    canRevert={canUndoEdit}
                    onRevert={onUndoEdit}
                  />
                </div>
              ) : null}
              {inpaintOpen && !generating ? null : (
                <ImageViewer
                  src={shown}
                  mosaic={mosaic && !generating}
                  onToggleMosaic={() => setMosaic((open) => !open)}
                  step={step}
                  image={image}
                  images={images}
                  total={total}
                  phase={phase}
                  generating={generating}
                  canSave={canSave}
                  canRegenerate={canRegenerate}
                  canRemove={canRemove}
                  removing={removing}
                  transparent={transparent}
                  index={index}
                  count={count}
                  onPrevious={onPrevious}
                  onNext={onNext}
                  onSave={onSave}
                  onCopy={onCopy}
                  onRegenerate={onRegenerate}
                  onEdit={() => {
                    setShowGallery(false);
                    if (editMode === "new") {
                      setEditMode("inpaint");
                    }
                  }}
                  onRemoveBackground={onRemoveBackground}
                  onSendTo3d={onSendTo3d}
                  meshFiles={meshFiles}
                  canUndo={canUndoEdit}
                  onUndo={onUndoEdit}
                  versions={versions}
                  versionIndex={versionIndex}
                  onSelectVersion={onSelectVersion}
                  previousSrc={previousSrc}
                />
              )}
            </>
          )}
        </div>
        {meshPick !== null ? (
          <MeshViewPicker
            key={meshPick.token}
            views={meshPick.views}
            primaryPath={meshPick.primaryPath}
            canAddCurrent={canAddCurrent}
            onAddPaths={onAddMeshPaths}
            onAddFromDisk={() => {
              void pickMeshImages().then((paths) => {
                if (paths.length > 0) {
                  onAddMeshPaths(paths);
                }
              });
            }}
            onAddCurrent={onAddCurrentViews}
            onConfirm={onConfirmMesh}
            onCancel={onCancelMesh}
          />
        ) : null}
      </main>
      {presetMode !== null ? (
        <ModelPresetDialog
          modelName={models.find((model) => model.id === modelId)?.name ?? modelId}
          initial={presetDraft}
          pending={presetMode === "generate"}
          hint={presetHint}
          onCancel={closePreset}
          onSave={commitPreset}
        />
      ) : null}
    </div>
  );
}
