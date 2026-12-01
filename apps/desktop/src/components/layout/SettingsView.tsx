import { Box, Boxes, Cpu, type LucideIcon, Play, ScrollText, Settings } from "lucide-react";
import { useTranslation } from "react-i18next";
import { queuedDownloadIds, useDownloadQueue } from "../../downloads/DownloadProvider";
import type { Theme } from "../../lib/preferences";
import type { ListedModel } from "../../native/models";
import type { PythonProgress } from "../../native/pythonEnv";
import { Button } from "../ui/button";
import { EnvironmentSection } from "./EnvironmentSection";
import { ExecutionSection } from "./ExecutionSection";
import { ExtraViewHeader } from "./ExtraViewHeader";
import { LogsSection } from "./LogsSection";
import { ModelsSection } from "./ModelsSection";
import { UpscaleFolder } from "./UpscaleFolder";

export const SETTING_SECTIONS = [
  "general",
  "hardware",
  "models",
  "environment",
  "execution",
  "logs",
] as const;

export type SettingSection = (typeof SETTING_SECTIONS)[number];

const SECTION_ICONS: Record<SettingSection, LucideIcon> = {
  general: Settings,
  hardware: Cpu,
  models: Boxes,
  environment: Box,
  execution: Play,
  logs: ScrollText,
};

type SettingsViewProps = {
  section: SettingSection;
  onSectionChange: (section: SettingSection) => void;
  theme: Theme;
  onThemeChange: (theme: Theme) => void;
  onLanguageChange: (language: "pt-BR" | "en") => void;
  imageBackend: string;
  recommendedBackend: string | null;
  onImageBackendChange: (backend: string) => void;
  hfTokenConfigured: boolean;
  onHfTokenSave: (token: string) => void;
  onHfTokenClear: () => void;
  models: ListedModel[];
  onRemove: (filename: string) => void;
  onMove?: (filename: string, library: string) => Promise<void> | void;
  onOpenFolder: () => void;
  onImport: () => void;
  onFolderChanged?: () => void;
  onFolderError?: (error: unknown) => void;
  onBack: () => void;
  onHome: () => void;
  onRedoSetup: () => void;
  environment: PythonProgress | null;
  onReinstallEnvironment: () => void;
  onRemoveEnvironment: () => void;
};

const IMAGE_BACKENDS = ["vulkan", "rocm", "cuda", "cpu"] as const;

export function SettingsView({
  section,
  onSectionChange,
  theme,
  onThemeChange,
  onLanguageChange,
  imageBackend,
  recommendedBackend,
  onImageBackendChange,
  hfTokenConfigured,
  onHfTokenSave,
  onHfTokenClear,
  models,
  onRemove,
  onMove,
  onOpenFolder,
  onImport,
  onFolderChanged,
  onFolderError,
  onBack,
  onHome,
  onRedoSetup,
  environment,
  onReinstallEnvironment,
  onRemoveEnvironment,
}: SettingsViewProps) {
  const { t, i18n } = useTranslation();
  const downloads = useDownloadQueue();

  return (
    <div className="flex min-h-0 flex-1 overflow-hidden">
      <nav
        aria-label={t("settings.title")}
        className="flex w-56 shrink-0 flex-col border-r border-zinc-200 dark:border-zinc-800"
      >
        <div className="shrink-0 border-b border-zinc-200 p-3 dark:border-zinc-800">
          <ExtraViewHeader onBack={onBack} onHome={onHome} />
        </div>
        <div className="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto p-3">
          {SETTING_SECTIONS.map((item) => {
            const Icon = SECTION_ICONS[item];
            return (
              <button
                key={item}
                type="button"
                aria-current={item === section ? "page" : undefined}
                onClick={() => onSectionChange(item)}
                className="flex items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-zinc-200 aria-[current=page]:bg-zinc-200 dark:hover:bg-zinc-800 dark:aria-[current=page]:bg-zinc-800"
              >
                <Icon aria-hidden="true" size={16} className="shrink-0" />
                {t(`settings.sections.${item}`)}
              </button>
            );
          })}
        </div>
      </nav>
      <section
        className={`flex min-h-0 min-w-0 flex-1 flex-col gap-4 p-6 ${section === "models" ? "overflow-hidden" : "overflow-y-auto"}`}
      >
        <h1 className="text-lg font-semibold">{t("settings.title")}</h1>
        <h2 className="text-base font-medium">{t(`settings.sections.${section}`)}</h2>
        {section === "general" ? (
          <div className="flex flex-col gap-6">
            <div className="flex max-w-sm flex-col gap-4 text-sm">
              <label className="flex flex-col gap-1">
                {t("settings.language")}
                <select
                  value={i18n.language}
                  onChange={(event) => onLanguageChange(event.target.value as "pt-BR" | "en")}
                  className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 dark:border-zinc-700 dark:bg-zinc-950"
                >
                  <option value="pt-BR">Português</option>
                  <option value="en">English</option>
                </select>
              </label>
              <fieldset className="flex gap-4">
                <legend className="mb-1">{t("settings.theme")}</legend>
                <label className="flex items-center gap-1.5">
                  <input
                    type="radio"
                    name="theme"
                    checked={theme === "light"}
                    onChange={() => onThemeChange("light")}
                  />
                  {t("settings.themeLight")}
                </label>
                <label className="flex items-center gap-1.5">
                  <input
                    type="radio"
                    name="theme"
                    checked={theme === "dark"}
                    onChange={() => onThemeChange("dark")}
                  />
                  {t("settings.themeDark")}
                </label>
              </fieldset>
            </div>
            <UpscaleFolder onError={onFolderError} />
          </div>
        ) : section === "hardware" ? (
          <div className="flex max-w-sm flex-col gap-3 text-sm">
            <label className="flex flex-col gap-1">
              {t("settings.backend")}
              <select
                value={imageBackend}
                onChange={(event) => onImageBackendChange(event.target.value)}
                className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 dark:border-zinc-700 dark:bg-zinc-950"
              >
                {IMAGE_BACKENDS.map((id) => (
                  <option key={id} value={id}>
                    {t(`setup.backends.${id}`)}
                  </option>
                ))}
              </select>
            </label>
            <p className="text-zinc-500">
              {t("settings.recommended", {
                backend: t(`setup.backends.${recommendedBackend ?? "vulkan"}`),
              })}
            </p>
            <p className="text-zinc-500">{t("settings.redoSetupHint")}</p>
            <Button variant="ghost" className="self-start" onClick={onRedoSetup}>
              {t("menu.help.redoSetup")}
            </Button>
          </div>
        ) : section === "models" ? (
          <ModelsSection
            hfTokenConfigured={hfTokenConfigured}
            onHfTokenSave={onHfTokenSave}
            onHfTokenClear={onHfTokenClear}
            models={models}
            progress={downloads.progress}
            queuedIds={queuedDownloadIds(downloads.waiting)}
            onDownload={(id) => {
              const model = models.find((item) => item.id === id);
              downloads.enqueueCatalog(id, model?.name ?? id);
            }}
            onDownloadHub={downloads.enqueueHub}
            onRemove={onRemove}
            onMove={onMove}
            onOpenFolder={onOpenFolder}
            onImport={onImport}
            onFolderChanged={onFolderChanged}
            onFolderError={onFolderError}
          />
        ) : section === "environment" ? (
          <EnvironmentSection
            progress={environment}
            onReinstall={onReinstallEnvironment}
            onRemove={onRemoveEnvironment}
          />
        ) : section === "execution" ? (
          <ExecutionSection />
        ) : (
          <LogsSection />
        )}
      </section>
    </div>
  );
}
