import { Crosshair } from "@phosphor-icons/react";
import { useOverview } from "./useOverview";

/** Where a symbol is drawn, otherwise the button to place it. */
export function Drawn({ at, label, onPlace }: { at: string; label: string; onPlace: () => void }) {
  // schematic with card sheets: boxes and cards come from there, not from the old symbols
  const native = useOverview()?.native ?? false;
  if (!at && native) return <span />;
  if (at)
    return (
      <span className="sg-mono sg-muted sps-at" title={label}>
        /{at}
      </span>
    );
  return (
    <button
      type="button"
      className="sg-btn sg-btn--icon"
      aria-label={label}
      title={label}
      onClick={(e) => {
        e.stopPropagation();
        onPlace();
      }}
    >
      <Crosshair size={14} />
    </button>
  );
}
