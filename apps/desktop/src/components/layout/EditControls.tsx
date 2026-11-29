import { useTranslation } from "react-i18next";
import type { EditMode, UpscaleScale, UpscaleStyle } from "../../lib/edit";
import { viewName } from "../../lib/meshViews";
import { Button } from "../ui/button";
import { ChoiceBlock, ChoiceGroup } from "../ui/choice";

const EDIT_KINDS: EditMode[] = ["vary", "inpaint", "tile", "upscale"];

function modeHint(mode: EditMode, t: (key: string) => string): string | null {
  if (mode === "vary") {
    return t("edit.hint.vary");
  }
  if (mode === "inpaint") {
    return t("edit.hint.inpaint");
  }
  if (mode === "tile") {
    return t("edit.hint.tile");
  }
  if (mode === "upscale") {
    return t("edit.hint.upscale");
  }
  return null;
}

type EditControlsProps = {
  mode: EditMode;
  onModeChange: (mode: EditMode) => void;
  strength: number;
  onStrengthChange: (value: number) => void;
  instruction?: string;
  onInstructionChange?: (value: string) => void;
  hasSource: boolean;
  hasMask: boolean;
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
};

const changeClass =
  "w-full resize-y rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100";

function ignoreInstruction(_value: string) {
  return undefined;
}

function ignoreReference() {
  return undefined;
}

function ignoreStyle(_style: UpscaleStyle) {
  return undefined;
}

function ignoreScale(_scale: UpscaleScale) {
  return undefined;
}

export function EditControls({
  mode,
  onModeChange,
  strength,
  onStrengthChange,
  instruction = "",
  onInstructionChange = ignoreInstruction,
  hasSource,
  hasMask,
  referencePath = null,
  onPickReference = ignoreReference,
  onClearReference = ignoreReference,
  upscaleStyle = "photo",
  onUpscaleStyleChange = ignoreStyle,
  upscaleScale = 4,
  onUpscaleScaleChange = ignoreScale,
  upscaleFolder = null,
  onPickFolder = ignoreReference,
  onClearFolder = ignoreReference,
  onPickSource = ignoreReference,
  onOpenNewImage = ignoreReference,
  upscaleDest = null,
  onPickDest = ignoreReference,
  onClearDest = ignoreReference,
  defaultDest = null,
}: EditControlsProps) {
  const { t } = useTranslation();
  const editing = mode !== "new";
  const adjusts = mode === "vary" || mode === "inpaint";
  const usesReference = referencePath !== null;
  const hint = modeHint(mode, t);
  const blocked =
    (mode === "vary" && !hasSource && !usesReference) ||
    (mode === "inpaint" && (!hasSource || !hasMask)) ||
    (mode === "upscale" && !hasSource && upscaleFolder === null);

  function setIntent(intent: "new" | "edit") {
    if (intent === "new") {
      onModeChange("new");
      return;
    }
    if (mode === "new") {
      onModeChange("inpaint");
    }
  }

  return (
    <div className="flex flex-col gap-3">
      <ChoiceGroup legend={t("edit.mode")}>
        <ChoiceBlock
          name="edit-intent"
          value="new"
          checked={!editing}
          label={t("edit.new")}
          description={t("edit.tip.new")}
          onChange={() => setIntent("new")}
        />
        <ChoiceBlock
          name="edit-intent"
          value="edit"
          checked={editing}
          label={t("edit.revise")}
          description={t("edit.tip.revise")}
          onChange={() => setIntent("edit")}
        />
      </ChoiceGroup>
      {editing ? (
        <ChoiceGroup legend={t("edit.kind")}>
          {EDIT_KINDS.map((item) => (
            <ChoiceBlock
              key={item}
              name="edit-mode"
              value={item}
              checked={mode === item}
              label={t(`edit.${item}`)}
              description={t(`edit.tip.${item}`)}
              onChange={onModeChange}
            />
          ))}
        </ChoiceGroup>
      ) : (
        <Button variant="ghost" className="justify-start" onClick={onOpenNewImage}>
          {t("edit.openNewImage")}
        </Button>
      )}
      {editing && mode !== "upscale" ? (
        <div className="flex flex-col gap-1 text-sm">
          <span>{t("edit.upscaleSource")}</span>
          {hasSource ? <p className="text-xs text-zinc-500">{t("edit.usingCurrent")}</p> : null}
          <Button variant="ghost" className="justify-start" onClick={onPickSource}>
            {t("edit.pickSource")}
          </Button>
        </div>
      ) : null}
      {mode === "upscale" ? (
        <UpscaleFields
          style={upscaleStyle}
          scale={upscaleScale}
          folder={upscaleFolder}
          hasSource={hasSource}
          onStyleChange={onUpscaleStyleChange}
          onScaleChange={onUpscaleScaleChange}
          onPickFolder={onPickFolder}
          onClearFolder={onClearFolder}
          onPickSource={onPickSource}
          dest={upscaleDest}
          defaultDest={defaultDest}
          onPickDest={onPickDest}
          onClearDest={onClearDest}
        />
      ) : (
        <div className="flex flex-col gap-1 text-sm">
          <span>{t("edit.reference")}</span>
          {referencePath ? (
            <div className="flex items-center gap-2">
              <span className="min-w-0 flex-1 truncate">{viewName(referencePath)}</span>
              <Button variant="ghost" onClick={onClearReference}>
                {t("edit.clearReference")}
              </Button>
            </div>
          ) : (
            <Button variant="ghost" className="justify-start" onClick={onPickReference}>
              {t("edit.pickReference")}
            </Button>
          )}
        </div>
      )}
      {adjusts ? (
        <label className="flex flex-col gap-1 text-sm">
          {t("edit.change")}
          <textarea
            aria-label={t("edit.change")}
            value={instruction}
            rows={3}
            className={changeClass}
            onChange={(event) => onInstructionChange(event.target.value)}
          />
        </label>
      ) : null}
      {adjusts ? <p className="text-xs text-zinc-500">{t("edit.changeHint")}</p> : null}
      {adjusts || usesReference ? (
        <label className="flex flex-col gap-1 text-sm">
          {t("edit.strength")}
          <input
            aria-label={t("edit.strength")}
            type="range"
            min={0.05}
            max={1}
            step={0.05}
            value={strength}
            onChange={(event) => onStrengthChange(Number(event.target.value))}
          />
          <span className="text-zinc-500">{Math.round(strength * 100)}%</span>
        </label>
      ) : null}
      {usesReference && mode === "new" ? (
        <p className="text-xs text-zinc-500">{t("edit.referenceHint")}</p>
      ) : null}
      {hint !== null ? <p className="text-xs text-zinc-500">{hint}</p> : null}
      {blocked ? (
        <p className="text-xs text-zinc-500">
          {mode === "upscale"
            ? t("edit.needUpscaleSource")
            : hasSource
              ? t("edit.needMask")
              : t("edit.needImage")}
        </p>
      ) : null}
    </div>
  );
}

function UpscaleFields({
  style,
  scale,
  folder,
  hasSource,
  onStyleChange,
  onScaleChange,
  onPickFolder,
  onClearFolder,
  onPickSource,
  dest,
  defaultDest,
  onPickDest,
  onClearDest,
}: {
  style: UpscaleStyle;
  scale: UpscaleScale;
  folder: string | null;
  hasSource: boolean;
  onStyleChange: (style: UpscaleStyle) => void;
  onScaleChange: (scale: UpscaleScale) => void;
  onPickFolder: () => void;
  onClearFolder: () => void;
  onPickSource: () => void;
  dest: string | null;
  defaultDest: string | null;
  onPickDest: () => void;
  onClearDest: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col gap-3">
      <ChoiceGroup legend={t("edit.upscaleStyle")}>
        <ChoiceBlock
          name="upscale-style"
          value="photo"
          checked={style === "photo"}
          label={t("edit.upscalePhoto")}
          description={t("edit.tip.upscalePhoto")}
          onChange={onStyleChange}
        />
        <ChoiceBlock
          name="upscale-style"
          value="anime"
          checked={style === "anime"}
          label={t("edit.upscaleAnime")}
          description={t("edit.tip.upscaleAnime")}
          onChange={onStyleChange}
        />
      </ChoiceGroup>
      <ChoiceGroup legend={t("edit.upscaleScale")} columns={3}>
        <ChoiceBlock
          name="upscale-scale"
          value="2"
          checked={scale === 2}
          label={t("edit.upscale2x")}
          description={t("edit.tip.upscale2x")}
          onChange={() => onScaleChange(2)}
        />
        <ChoiceBlock
          name="upscale-scale"
          value="4"
          checked={scale === 4}
          label={t("edit.upscale4x")}
          description={t("edit.tip.upscale4x")}
          onChange={() => onScaleChange(4)}
        />
        <ChoiceBlock
          name="upscale-scale"
          value="8"
          checked={scale === 8}
          label={t("edit.upscale8x")}
          description={t("edit.tip.upscale8x")}
          onChange={() => onScaleChange(8)}
        />
      </ChoiceGroup>
      <div className="flex flex-col gap-1 text-sm">
        <span>{t("edit.upscaleSource")}</span>
        {folder ? (
          <div className="flex items-center gap-2">
            <span className="min-w-0 flex-1 truncate">{viewName(folder)}</span>
            <Button variant="ghost" onClick={onClearFolder}>
              {t("edit.clearFolder")}
            </Button>
          </div>
        ) : (
          <>
            <p className="text-xs text-zinc-500">
              {hasSource ? t("edit.usingCurrent") : t("edit.needUpscaleSource")}
            </p>
            <Button variant="ghost" className="justify-start" onClick={onPickSource}>
              {t("edit.pickSource")}
            </Button>
            <Button variant="ghost" className="justify-start" onClick={onPickFolder}>
              {t("edit.pickFolder")}
            </Button>
          </>
        )}
      </div>
      {scale === 4 ? <p className="text-xs text-zinc-500">{t("edit.upscaleSizeHint")}</p> : null}
      {scale === 8 ? <p className="text-xs text-zinc-500">{t("edit.upscaleSizeHint8")}</p> : null}
      <div className="flex flex-col gap-1 text-sm">
        <span>{t("edit.upscaleDest")}</span>
        {dest ? (
          <div className="flex items-center gap-2">
            <span className="min-w-0 flex-1 truncate">{viewName(dest)}</span>
            <Button variant="ghost" onClick={onClearDest}>
              {t("edit.clearDest")}
            </Button>
          </div>
        ) : (
          <>
            {defaultDest ? (
              <span className="min-w-0 truncate text-zinc-500">{viewName(defaultDest)}</span>
            ) : null}
            <p className="text-xs text-zinc-500">{t("edit.usingDefaultDest")}</p>
            <Button
              variant="ghost"
              className="justify-start"
              disabled={!hasSource && folder === null}
              onClick={onPickDest}
            >
              {t("edit.pickDest")}
            </Button>
          </>
        )}
        <p className="text-xs text-zinc-500">{t("edit.destConfirmHint")}</p>
      </div>
    </div>
  );
}

export function editReady(
  mode: EditMode,
  hasSource: boolean,
  hasMask: boolean,
  hasReference = false,
  hasFolder = false,
): boolean {
  if (mode === "upscale") {
    return hasSource || hasFolder;
  }
  if (mode === "vary") {
    return hasSource || hasReference;
  }
  if (mode === "inpaint") {
    return hasSource && hasMask;
  }
  return true;
}
