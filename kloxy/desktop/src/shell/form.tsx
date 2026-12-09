// Small form parts the windows share: toolbar, segmented switch, check box, a number from an input field.

import type { ReactNode } from "react";

/** Zahl aus einem Eingabefeld (Komma oder Punkt); leer oder unlesbar = null. */
export const toNum = (s: string): number | null => {
  const t = s.trim().replace(",", ".");
  if (!t) return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : null;
};

export const cell = { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" } as const;

/** Kopfzeile mit Suche und Auswahl, bleibt beim Scrollen oben. */
export const Toolbar = ({ children }: { children: ReactNode }) => (
  <div style={{ display: "flex", gap: 8, alignItems: "center", padding: "8px var(--form-pad)", position: "sticky", top: 0, background: "var(--surface-raised)", zIndex: 1, borderBottom: "1px solid var(--line)" }}>{children}</div>
);

export const Seg = <T extends string>({ value, items, onChange }: { value: T; items: [T, string][]; onChange: (v: T) => void }) => (
  <div className="sg-seg" role="tablist">
    {items.map(([k, l]) => (
      <button key={k} type="button" role="tab" aria-selected={value === k} className={`sg-btn ${value === k ? "sg-btn--primary" : "sg-btn--secondary"}`} onClick={() => onChange(k)}>{l}</button>
    ))}
  </div>
);

export const Check = ({ label, value, onChange, title }: { label: string; value: boolean; onChange: (v: boolean) => void; title?: string }) => (
  <label className="sg-cb" title={title}><input type="checkbox" checked={value} onChange={(e) => onChange(e.target.checked)} />{label}</label>
);
