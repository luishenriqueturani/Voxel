import { useEffect, useRef, useState } from "react";
import { cfgRange, clampCfg, maskCfgInput } from "../../lib/cfgRange";

type CfgFieldProps = {
  family?: string | null;
  value: number;
  onChange: (cfg: number) => void;
  id?: string;
  className: string;
  "aria-label"?: string;
};

export function CfgField({
  family = null,
  value,
  onChange,
  id,
  className,
  "aria-label": ariaLabel,
}: CfgFieldProps) {
  const range = cfgRange(family);
  const [draft, setDraft] = useState<string | null>(null);
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;

  useEffect(() => {
    const next = clampCfg(family, value);
    if (next !== value) {
      onChangeRef.current(next);
    }
  }, [family, value]);

  return (
    <input
      id={id}
      type="number"
      inputMode="decimal"
      aria-label={ariaLabel}
      className={className}
      value={draft ?? String(value)}
      min={range.min}
      max={range.max}
      step={range.step}
      onKeyDown={(event) => {
        if (["e", "E", "+", "-"].includes(event.key)) {
          event.preventDefault();
        }
      }}
      onFocus={() => setDraft(String(value))}
      onChange={(event) => {
        const masked = maskCfgInput(event.target.value, family);
        setDraft(masked.draft);
        if (masked.commit !== null) {
          onChange(masked.commit);
        }
      }}
      onBlur={() => {
        onChange(clampCfg(family, Number(draft ?? value)));
        setDraft(null);
      }}
    />
  );
}
