import { useTranslation } from "react-i18next";
import type { EditMode } from "../../lib/edit";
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
};

const changeClass =
  "w-full resize-y rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100";

function ignoreInstruction(_value: string) {
  return undefined;
}

function ignoreReference() {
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
}: EditControlsProps) {
  const { t } = useTranslation();
  const editing = mode !== "new";
  const adjusts = mode === "vary" || mode === "inpaint";
  const usesReference = referencePath !== null;
  const hint = modeHint(mode, t);
  const blocked =
    (mode === "vary" && !hasSource && !usesReference) ||
    (mode === "inpaint" && (!hasSource || !hasMask));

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
      ) : null}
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
      {mode === "upscale" ? <p className="text-xs text-zinc-500">{t("edit.upscaleSoon")}</p> : null}
      {blocked ? (
        <p className="text-xs text-zinc-500">
          {hasSource ? t("edit.needMask") : t("edit.needImage")}
        </p>
      ) : null}
    </div>
  );
}

export function editReady(
  mode: EditMode,
  hasSource: boolean,
  hasMask: boolean,
  hasReference = false,
): boolean {
  if (mode === "upscale") {
    return false;
  }
  if (mode === "vary") {
    return hasSource || hasReference;
  }
  if (mode === "inpaint") {
    return hasSource && hasMask;
  }
  return true;
}
