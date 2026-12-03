import { useTranslation } from "react-i18next";
import { addLora, clampLoraStrength, LORA_MAX, type LoraPick } from "../../lib/lora";
import { Button } from "../ui/button";
import { Select } from "../ui/select";

export type LoraOption = { id: string; name: string; compatible?: boolean };

type LoraFieldsProps = {
  options: readonly LoraOption[];
  value: readonly LoraPick[];
  onChange: (value: LoraPick[]) => void;
  inherited?: boolean;
  onInherit?: () => void;
};

export function LoraFields({
  options,
  value,
  onChange,
  inherited = false,
  onInherit,
}: LoraFieldsProps) {
  const { t } = useTranslation();
  const usable = options.filter((option) => option.compatible !== false);
  const unused = usable.filter((option) => !value.some((pick) => pick.id === option.id));
  const picks = value.map((pick) => {
    const option = options.find((entry) => entry.id === pick.id);
    return { ...pick, name: option?.name ?? pick.id, mismatch: option?.compatible === false };
  });

  return (
    <fieldset className="flex min-w-0 w-full flex-col gap-2 overflow-hidden">
      <legend className="text-sm font-medium">{t("panel.loras")}</legend>
      {inherited ? <p className="text-xs text-zinc-500">{t("flows.loraInherit")}</p> : null}
      {options.length === 0 ? <p className="text-xs text-zinc-500">{t("panel.noLora")}</p> : null}
      {options.length > 0 && usable.length === 0 ? (
        <p className="text-xs text-zinc-500">{t("panel.noLoraForModel")}</p>
      ) : null}
      {picks.map((pick) => (
        <div key={pick.id} className="flex min-w-0 flex-col gap-1">
          <span className="truncate text-sm font-normal" title={pick.name}>
            {pick.name}
          </span>
          {pick.mismatch ? (
            <p className="text-xs text-amber-700 dark:text-amber-400">{t("panel.loraMismatch")}</p>
          ) : null}
          <div className="flex min-w-0 items-center gap-2">
            <input
              type="range"
              min={0}
              max={2}
              step={0.05}
              value={pick.strength}
              aria-label={t("panel.loraStrength", { name: pick.name })}
              className="min-w-0 flex-1"
              onChange={(event) =>
                onChange(
                  value.map((entry) =>
                    entry.id === pick.id
                      ? { ...entry, strength: clampLoraStrength(Number(event.target.value)) }
                      : entry,
                  ),
                )
              }
            />
            <span className="w-8 shrink-0 text-right text-xs font-normal">
              {pick.strength.toFixed(2)}
            </span>
            <Button
              variant="ghost"
              className="shrink-0 px-2"
              onClick={() => onChange(value.filter((entry) => entry.id !== pick.id))}
            >
              {t("panel.loraRemove")}
            </Button>
          </div>
        </div>
      ))}
      {unused.length > 0 && value.length < LORA_MAX ? (
        <Select
          aria-label={t("panel.loraAdd")}
          value=""
          options={[
            { value: "", label: t("panel.loraAdd") },
            ...unused.map((option) => ({ value: option.id, label: option.name })),
          ]}
          onChange={(id) => {
            if (id !== "") {
              onChange(addLora(value, id));
            }
          }}
        />
      ) : null}
      {onInherit === undefined ? null : inherited ? (
        <Button variant="ghost" onClick={() => onChange([])}>
          {t("flows.loraClear")}
        </Button>
      ) : (
        <Button variant="ghost" onClick={onInherit}>
          {t("flows.loraUseFlow")}
        </Button>
      )}
    </fieldset>
  );
}
