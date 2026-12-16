// Building blocks shared by the sheet dialogs: the modal frame, a labelled row, a path display and closing.

import type { ReactNode } from "react";
import { store } from "../../state";
import { base } from "../pageDialogsLogic";

export function Modal({ title, hint, children, action, actionLabel, danger, disabled, error, onClose, extra }: { extra?: { label: string; danger?: boolean; onClick: () => void }; title: string; hint?: string; children: ReactNode; action: () => void; actionLabel: string; danger?: boolean; disabled?: boolean; error: string; onClose: () => void }) {
  return (
    <div style={{ position: "fixed", inset: 0, background: "var(--scrim, rgba(0,0,0,.45))", display: "grid", placeItems: "center", zIndex: 50 }} onMouseDown={onClose}>
      <div
        className="sg-pop"
        role="dialog"
        aria-label={title}
        style={{ width: 460, padding: 0 }}
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape") onClose();
          else if (e.key === "Enter" && !disabled && (e.target as HTMLElement).tagName !== "BUTTON") action();
        }}
      >
        <div className="sg-ins-head"><b>{title}</b></div>
        <div className="sg-dlg-body">{children}</div>
        {hint && <div className="sg-dlg-hint">{hint}</div>}
        {error && <div className="sg-dlg-err">{error}</div>}
        <div className="sg-dlg-foot">
          {extra && <button type="button" className="sg-btn sg-btn--secondary" style={extra.danger ? { color: "var(--danger)", borderColor: "var(--danger)", marginRight: "auto" } : { marginRight: "auto" }} onClick={extra.onClick}>{extra.label}</button>}
          <button type="button" className="sg-btn sg-btn--secondary" onClick={onClose}>Abbrechen</button>
          <button type="button" className={`sg-btn ${danger ? "sg-btn--secondary" : "sg-btn--primary"}`} style={danger ? { color: "var(--danger)", borderColor: "var(--danger)" } : undefined} disabled={disabled} onClick={action}>{actionLabel}</button>
        </div>
      </div>
    </div>
  );
}

export const Row = ({ label, children }: { label: string; children: ReactNode }) => (
  <div className="sg-field">
    <label>{label}</label>
    {children}
  </div>
);

export const close = () => store.set({ dialog: "" });

/** Path display with a pick button. */
export function PathPick({ value, onPick }: { value: string; onPick: () => void }) {
  return (
    <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
      <span className="sg-input" style={{ flex: 1, overflow: "hidden", whiteSpace: "nowrap", textOverflow: "ellipsis", display: "block", lineHeight: "calc(var(--h-field) - 2px)" }} title={value}>{base(value)}</span>
      <button type="button" className="sg-btn sg-btn--secondary" onClick={onPick}>Wählen …</button>
    </div>
  );
}
