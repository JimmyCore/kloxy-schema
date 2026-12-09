import { useEffect, useRef, type ReactNode } from "react";
import { closePanel } from "../../shell/panels/index";

/** Window without a main action (lists, reconciliation): fixed width, content scrolls, "Schliessen" at the bottom. */
export function Win({ title, width = 720, children, footer, onClose = closePanel }: { title: string; width?: number; children: ReactNode; footer?: ReactNode; onClose?: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => ref.current?.focus(), []);
  return (
    <div style={{ position: "fixed", inset: 0, background: "var(--scrim, rgba(0,0,0,.45))", display: "grid", placeItems: "center", zIndex: 50 }} onMouseDown={onClose}>
      <div
        ref={ref}
        tabIndex={-1}
        className="sg-pop"
        role="dialog"
        aria-label={title}
        style={{ width, maxWidth: "calc(100vw - 32px)", padding: 0, outline: "none", display: "flex", flexDirection: "column", maxHeight: "calc(100vh - 48px)" }}
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape") onClose();
        }}
      >
        <div className="sg-ins-head"><b>{title}</b></div>
        <div style={{ flex: 1, minHeight: 0, overflow: "auto" }}>{children}</div>
        <div style={{ display: "flex", justifyContent: "flex-end", alignItems: "center", gap: 8, padding: "10px var(--form-pad)", borderTop: "1px solid var(--line)" }}>
          {footer}
          <button type="button" className="sg-btn sg-btn--secondary" onClick={onClose}>Schliessen</button>
        </div>
      </div>
    </div>
  );
}

/** Message line under the content: result of the last command or an error (fixed height, nothing jumps). */
export function Status({ message, error }: { message: string; error: string }) {
  return (
    <div style={{ minHeight: 32, padding: "6px var(--form-pad)", borderTop: "1px solid var(--line)", lineHeight: "18px", userSelect: "text", color: error ? "var(--danger)" : "var(--ink-muted)" }}>
      {error || message}
    </div>
  );
}

export const Section = ({ children }: { children: ReactNode }) => (
  <div style={{ padding: "10px var(--form-pad) 4px", fontSize: 11, fontWeight: 600, color: "var(--ink-muted)" }}>{children}</div>
);
