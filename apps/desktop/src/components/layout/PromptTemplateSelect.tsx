import { useTranslation } from "react-i18next";
import { composeGeneration } from "../../lib/templatePrompt";
import type { PromptTemplate } from "../../native/templates";
import { Select } from "../ui/select";

type PromptTemplateSelectProps = {
  templates: PromptTemplate[];
  templateId: string;
  prompt: string;
  negativePrompt: string;
  showPreview?: boolean;
  onChange: (id: string) => void;
};

export function PromptTemplateSelect({
  templates,
  templateId,
  prompt,
  negativePrompt,
  showPreview = true,
  onChange,
}: PromptTemplateSelectProps) {
  const { t } = useTranslation();
  const selected = templates.find((entry) => entry.id === templateId) ?? null;
  const preview =
    selected === null ? null : composeGeneration(selected, prompt, negativePrompt).prompt;
  const options = [
    { value: "", label: t("panel.noTemplate") },
    ...templates.map((entry) => ({ value: entry.id, label: entry.name })),
  ];

  return (
    <div className="flex flex-col gap-1">
      <span className="flex flex-col gap-1 text-sm font-medium">
        {t("panel.template")}
        <Select
          aria-label={t("panel.template")}
          value={templateId}
          options={options}
          onChange={onChange}
        />
      </span>
      {!showPreview || preview === null || preview === "" ? null : (
        <p className="line-clamp-2 text-xs text-zinc-500">{preview}</p>
      )}
    </div>
  );
}
