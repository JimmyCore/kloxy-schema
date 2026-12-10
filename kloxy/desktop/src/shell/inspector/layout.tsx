// Building blocks of the inspector's layout: labelled fields, value pairs, icon switches, read-only rows, collapsible
// sections and colour swatches.

import { CaretDown, CaretRight } from "@phosphor-icons/react";
import { useState, type ReactNode } from "react";

export const Field = ({ label, tip, top, mono, children }: { label: string; tip?: string; top?: boolean; mono?: boolean; children: ReactNode }) => (
  <div className={`sg-field${top ? " is-top" : ""}`}>
    <label title={tip} className={mono ? "sg-mono sg-muted" : undefined}>{label}</label>
    {children}
  </div>
);

/** Two values in the field column (position X/Y, size W/H); a single value takes the left half. */
export const Pair = ({ label, tip, mono, children }: { label: string; tip?: string; mono?: boolean; children: ReactNode }) => (
  <Field label={label} tip={tip} mono={mono}>
    <div className="sg-pair">{children}</div>
  </Field>
);

/** Row of icon switches (align, text alignment). */
export const IconSeg = ({ label, items }: { label: string; items: { key: string | number; tip: string; icon: ReactNode; on?: boolean; off?: boolean; run: () => void }[] }) => (
  <div className="sg-seg is-icons" role="group" aria-label={label}>
    {items.map((it) => (
      <span key={it.key} role="button" tabIndex={it.off ? -1 : 0} className={`sg-toggle${it.on ? " is-on" : ""}`} title={it.tip} aria-label={it.tip} aria-pressed={it.on} aria-disabled={it.off} onClick={() => !it.off && it.run()}>
        {it.icon}
      </span>
    ))}
  </div>
);

export const ReadRow = ({ label, value, mono }: { label: string; value: string; mono?: boolean }) => (
  <div className="sg-field">
    <label>{label}</label>
    <span className={mono ? "sg-mono" : ""} style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", userSelect: "text" }} title={value}>{value}</span>
  </div>
);

/** The column remembers collapsed sections beyond the selection. */
const closed = new Set<string>(["mirror", "links"]);

export function Sec({ id, title, count, children }: { id: string; title: string; count?: number | string; children: ReactNode }) {
  const [, bump] = useState(0);
  const open = !closed.has(id);
  const Caret = open ? CaretDown : CaretRight;
  return (
    <div className="sg-isec">
      <div
        role="button"
        tabIndex={0}
        aria-expanded={open}
        className="sg-isec-head"
        title={open ? "Einklappen" : "Aufklappen"}
        onClick={() => {
          if (!closed.delete(id)) closed.add(id);
          bump((n) => n + 1);
        }}
      >
        <span className="t">{title}</span>
        <span className="ln" />
        {count !== undefined && <span className="n sg-mono">{count}</span>}
        <Caret size={12} className="c" aria-hidden="true" />
      </div>
      {open && <div className="sg-isec-body">{children}</div>}
    </div>
  );
}

export function Swatches({ colors, current, onPick, label }: { colors: [string, string, string][]; current: string | null; onPick: (code: string) => void; label: string }) {
  return (
    <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }} role="group" aria-label={label}>
      {colors.map(([code, name, hex]) => (
        <button key={code} type="button" title={name} aria-label={name} aria-pressed={current === code} onClick={() => onPick(code)} style={{ width: 18, height: 18, padding: 0, borderRadius: 3, background: hex, border: current === code ? "2px solid var(--ink)" : "1px solid var(--line-strong)", outline: current === code ? "1px solid var(--surface-1)" : "none", outlineOffset: -3 }} />
      ))}
    </div>
  );
}
