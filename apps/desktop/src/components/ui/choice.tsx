import type { ReactNode } from "react";
import { cn } from "../../lib/cn";

type ChoiceBlockProps<T extends string> = {
  name: string;
  value: T;
  checked: boolean;
  label: string;
  description?: string;
  disabled?: boolean;
  onChange: (value: T) => void;
};

export function ChoiceBlock<T extends string>({
  name,
  value,
  checked,
  label,
  description,
  disabled = false,
  onChange,
}: ChoiceBlockProps<T>) {
  const tipId = description === undefined ? undefined : `${name}-${value}-tip`;

  return (
    <label
      className={cn(
        "flex cursor-pointer flex-col gap-1 rounded-lg border px-3 py-2 text-sm transition-colors",
        "has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-offset-2 has-[:focus-visible]:outline-zinc-400",
        checked
          ? "border-navy-400 bg-navy-500/25 dark:border-navy-300 dark:bg-navy-400/25"
          : "border-zinc-300 bg-transparent hover:border-navy-400/70 hover:bg-navy-500/10 dark:border-zinc-700 dark:hover:border-navy-500",
        disabled && "pointer-events-none opacity-50",
      )}
    >
      <input
        type="radio"
        className="sr-only"
        name={name}
        value={value}
        checked={checked}
        disabled={disabled}
        aria-label={label}
        aria-describedby={tipId}
        onChange={() => onChange(value)}
      />
      <span aria-hidden="true" className="pointer-events-none font-medium">
        {label}
      </span>
      {description === undefined ? null : (
        <span
          id={tipId}
          className="pointer-events-none line-clamp-2 text-xs leading-snug font-normal text-zinc-500"
        >
          {description}
        </span>
      )}
    </label>
  );
}

type ChoiceGroupProps = {
  legend: string;
  columns?: 2 | 3;
  children: ReactNode;
};

export function ChoiceGroup({ legend, columns = 2, children }: ChoiceGroupProps) {
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-0.5 text-sm font-medium">{legend}</legend>
      <div className={columns === 3 ? "grid grid-cols-3 gap-2" : "grid grid-cols-2 gap-2"}>
        {children}
      </div>
    </fieldset>
  );
}
