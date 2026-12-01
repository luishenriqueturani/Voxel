import { ChevronLeft } from "lucide-react";
import { useTranslation } from "react-i18next";
import { cn } from "../../lib/cn";
import { Button } from "../ui/button";
import { BrandMark } from "../ui/BrandMark";

type ExtraViewHeaderProps = {
  onBack: () => void;
  onHome: () => void;
  className?: string;
};

export function ExtraViewHeader({ onBack, onHome, className }: ExtraViewHeaderProps) {
  const { t } = useTranslation();
  return (
    <div className={cn("flex items-center gap-1", className)}>
      <Button variant="ghost" className="min-w-0 justify-start px-2" onClick={onBack}>
        <ChevronLeft aria-hidden="true" size={16} />
        {t("settings.back")}
      </Button>
      <button
        type="button"
        className="shrink-0 rounded-md p-1 hover:bg-zinc-200 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-500 dark:hover:bg-zinc-800"
        aria-label={t("nav.home")}
        onClick={onHome}
      >
        <BrandMark size={28} />
      </button>
    </div>
  );
}
