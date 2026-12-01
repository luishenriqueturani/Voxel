import { useTranslation } from "react-i18next";
import type { HardwareChange } from "../../native/setup";

type HardwareChangeNoticeProps = {
  change: HardwareChange | null;
  onRedo: () => void;
  onDismiss: () => void;
};

export function HardwareChangeNotice({ change, onRedo, onDismiss }: HardwareChangeNoticeProps) {
  const { t } = useTranslation();
  if (change === null) {
    return null;
  }
  const profileChanged =
    change.previousProfile !== null && change.previousProfile !== change.profile;
  return (
    <div
      role="status"
      className="flex items-start gap-4 border-b border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-950 dark:border-amber-800 dark:bg-amber-950 dark:text-amber-100"
    >
      <p className="flex-1">
        {t("hardwareChange.body")}
        {change.gpu !== null ? ` ${t("hardwareChange.gpu", { gpu: change.gpu })}` : null}
        {change.driver !== null
          ? ` ${t("hardwareChange.driver", { driver: change.driver })}`
          : null}
        {change.rocm !== null ? ` ${t("hardwareChange.rocm", { rocm: change.rocm })}` : null}
        {profileChanged
          ? ` ${t("hardwareChange.profile", { profile: t(`setup.profiles.${change.profile}`) })}`
          : null}
      </p>
      <button
        type="button"
        className="shrink-0 rounded-md border border-amber-400 px-3 py-1 dark:border-amber-700"
        onClick={onRedo}
      >
        {t("menu.help.redoSetup")}
      </button>
      <button
        type="button"
        className="shrink-0 rounded-md border border-amber-400 px-3 py-1 dark:border-amber-700"
        onClick={onDismiss}
      >
        {t("hardwareChange.dismiss")}
      </button>
    </div>
  );
}
