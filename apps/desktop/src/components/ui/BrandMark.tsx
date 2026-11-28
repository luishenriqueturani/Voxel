import mark from "../../assets/mark.png";
import { cn } from "../../lib/cn";

type BrandMarkProps = {
  size?: number;
  withName?: boolean;
  className?: string;
};

export function BrandMark({ size = 32, withName = false, className }: BrandMarkProps) {
  return (
    <span className={cn("flex items-center gap-2", className)}>
      <img
        src={mark}
        alt=""
        width={size}
        height={size}
        className="shrink-0 rounded-md"
        draggable={false}
      />
      {withName ? <span className="text-sm font-semibold tracking-wide">Voxel</span> : null}
    </span>
  );
}
