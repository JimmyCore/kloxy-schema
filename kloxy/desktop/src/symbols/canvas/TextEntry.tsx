// Input for a new text, placed where the text will go: Enter takes it over, Esc drops it, leaving the field takes it over.

import { sx, sy, type View } from "./draw";
import type { P } from "./geom";

export function TextEntry({ at, view, size, value, onChange, onCommit, onCancel }: {
  at: P;
  view: View;
  /** size of the surface in pixels, keeps the input inside */
  size: [number, number];
  value: string;
  onChange: (v: string) => void;
  onCommit: () => void;
  onCancel: () => void;
}) {
  return (
    <input
      className="sg-input"
      autoFocus
      value={value}
      placeholder="Text, dann Enter"
      aria-label="Neuer Text"
      style={{ position: "absolute", left: Math.max(4, Math.min(size[0] - 180, sx(view, at[0]))), top: Math.max(4, Math.min(size[1] - 30, sy(view, at[1]) - 12)), width: 170 }}
      onChange={(e) => onChange(e.target.value)}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") onCommit();
        if (e.key === "Escape") onCancel();
      }}
      onBlur={onCommit}
    />
  );
}
