import * as Popover from "@radix-ui/react-popover";
import { ChevronDown } from "lucide-react";
import { useState } from "react";
import { cn } from "../../lib/cn";

export type SelectOption = {
  value: string;
  label: string;
  group?: string;
};

type SelectProps = {
  id?: string;
  value: string;
  options: readonly SelectOption[];
  onChange: (value: string) => void;
  disabled?: boolean;
  "aria-label": string;
};

export const selectTriggerClass =
  "flex w-full min-w-0 items-center justify-between gap-2 rounded-lg border border-zinc-300 bg-transparent px-3 py-2 text-left text-sm transition-colors hover:border-navy-400/70 hover:bg-navy-500/10 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-navy-400 disabled:pointer-events-none disabled:opacity-50 dark:border-zinc-700 dark:hover:border-navy-500";

export function Select({
  id,
  value,
  options,
  onChange,
  disabled = false,
  "aria-label": ariaLabel,
}: SelectProps) {
  const [open, setOpen] = useState(false);
  const selected = options.find((item) => item.value === value) ?? options[0];

  return (
    <Popover.Root open={open} onOpenChange={setOpen} modal={false}>
      <Popover.Trigger asChild>
        <button
          id={id}
          type="button"
          role="combobox"
          aria-label={ariaLabel}
          aria-haspopup="listbox"
          aria-expanded={open}
          disabled={disabled}
          className={selectTriggerClass}
        >
          <span className="min-w-0 truncate">{selected?.label ?? ""}</span>
          <ChevronDown size={16} aria-hidden="true" className="shrink-0 text-zinc-400" />
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          data-voxel-select=""
          align="start"
          sideOffset={4}
          className="z-50 max-h-56 overflow-auto rounded-lg border border-zinc-300 bg-white p-1 shadow-lg dark:border-navy-400 dark:bg-navy-900"
          style={{ width: "var(--radix-popover-trigger-width)" }}
        >
          <div role="listbox" aria-label={ariaLabel}>
            {options.map((item, index) => {
              const active = item.value === value;
              const previous = options[index - 1];
              const showGroup =
                item.group !== undefined && item.group !== "" && item.group !== previous?.group;
              return (
                <div key={item.value}>
                  {showGroup ? (
                    <div className="px-3 pt-1.5 pb-0.5 text-xs font-medium text-zinc-500">
                      {item.group}
                    </div>
                  ) : null}
                  <Popover.Close asChild>
                    <button
                      type="button"
                      role="option"
                      aria-selected={active}
                      className={cn(
                        "flex w-full rounded-md px-3 py-2 text-left text-sm transition-colors",
                        active
                          ? "border border-navy-400 bg-navy-500/25 dark:border-navy-300 dark:bg-navy-400/25"
                          : "border border-transparent hover:bg-navy-500/10 dark:hover:bg-navy-500/20",
                      )}
                      onClick={() => onChange(item.value)}
                    >
                      {item.label}
                    </button>
                  </Popover.Close>
                </div>
              );
            })}
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
