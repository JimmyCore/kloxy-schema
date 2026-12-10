import { Crosshair } from "@phosphor-icons/react";

/** Where a symbol is drawn, otherwise the button to place it. */
export function Drawn({ at, label, onPlace }: { at: string; label: string; onPlace: () => void }) {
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
