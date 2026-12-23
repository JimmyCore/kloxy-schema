// Shared project dialogs and UI updates after project edits.

import { drawingQueue } from "../sheet/inputQueue";
import { ClockCounterClockwise, GearSix, ListBullets, X } from "@phosphor-icons/react";
import { listen } from "@tauri-apps/api/event";
import { useState, type ReactNode } from "react";
import { applyPages } from "../commands/open";
import { changeSettings, getSettings } from "../commands/settings";
import { core, type Flags } from "../ipc";
import { refreshProject } from "./sync";
import { applyFlags, refreshSheets, store } from "../state";
import { ICONS } from "../shell/icons";
import { useEscape } from "../shell/panels/layer";

// Icons used only by these dialogs.
Object.assign(ICONS, { "proj.settings": GearSix, "proj.revisions": ClockCounterClockwise, "lists.manage": ListBullets });

 // Keep the dialog open on outside clicks to protect user input.
 // Bare dialogs control their own layout.
export function Win({ title, icon, width = 640, height, room = 220, hint, error, children, footer, onClose, bare }: { title: string; icon?: ReactNode; width?: number; height?: number; room?: number; hint?: ReactNode; error?: string; children: ReactNode; footer: ReactNode; onClose: () => void; bare?: boolean }) {
  useEscape(onClose);
  // `room`: the height left free above and below the window, with its title and footer
  const size: React.CSSProperties = { maxHeight: `calc(100vh - ${room}px)`, ...(height ? { height: `min(${height}px, calc(100vh - ${room}px))` } : {}) };
  return (
    <div style={{ position: "fixed", inset: 0, background: "var(--scrim, rgba(0,0,0,.45))", display: "grid", placeItems: "center", zIndex: 50 }}>
      <div className="sg-pop" role="dialog" aria-label={title} style={{ width, maxWidth: "calc(100vw - 32px)", padding: 0, display: "flex", flexDirection: "column" }}>
        <div className="sg-ins-head">
          {icon}
          <b>{title}</b>
          {icon && <button type="button" className="sg-btn sg-btn--icon" aria-label="Schliessen" style={{ marginLeft: "auto" }} onClick={onClose}><X size={14} /></button>}
        </div>
        {bare ? <div style={{ display: "grid", minHeight: 0, ...size }}>{children}</div> : <div className="sg-dlg-body" style={size}>{children}</div>}
        {hint && <div className="sg-dlg-hint">{hint}</div>}
        {error && <div className="sg-dlg-err">{error}</div>}
        <div className="sg-dlg-foot">{footer}</div>
      </div>
    </div>
  );
}

export const Btn = ({ id, children, onClick, primary, disabled, danger, title }: { id?: string; children: ReactNode; onClick: () => void; primary?: boolean; disabled?: boolean; danger?: boolean; title?: string }) => (
  <button type="button" id={id} className={`sg-btn ${primary ? "sg-btn--primary" : danger ? "sg-btn--danger" : "sg-btn--secondary"}`} disabled={disabled} title={title} onClick={onClick}>{children}</button>
);

// Multiline row with a top-aligned label.
export const RowAuto = ({ label, children }: { label: string; children: ReactNode }) => (
  <div className="sg-field" style={{ alignItems: "start" }}>
    <label style={{ lineHeight: "var(--form-row)" }}>{label}</label>
    <div style={{ minWidth: 0, paddingTop: 2, paddingBottom: 2 }}>{children}</div>
  </div>
);

// Section heading.
export const Section = ({ children }: { children: ReactNode }) => <div className="sg-section">{children}</div>;

// Optional help text below a control.
export const Note = ({ children, under, check }: { children: ReactNode; under?: boolean; check?: boolean }) => <div className={`sg-note${under ? " is-under" : check ? " is-check" : ""}`}>{children}</div>;

// Expose busy state and report errors in the dialog.
export function useAction() {
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    setErr("");
    try {
      await f();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };
  return { err, setErr, busy, run };
}

// Update the document state and detect changes to the page list.
export async function afterChange(r: { message?: string; changed: number[]; gen: number; flags: Flags }) {
  applyFlags(r.flags);
  // the project tree and other readers of the project file read again
  window.dispatchEvent(new Event("kloxy-project"));
  if (r.message) store.set({ message: r.message });
  if (!r.changed.length) return;
  const w = await core.workspace();
  const have = store.get().pages;
  const same = w.pages.length === have.length && w.pages.every((p, i) => p.num === have[i].num && p.title === have[i].title);
  if (!same) {
    applyPages(w, 0);
  } else {
    refreshSheets(r.changed, r.gen);
    refreshProject();
  }
}

// Follow-up only changes linked text on existing sheets.
export async function startFollowSync() {
  await listen("follow", () => {
    void drawingQueue.run(async () => {
      const r = await core.takeFollow();
      if (!r) return;
      applyFlags(r.flags);
      if (r.message) store.set({ message: r.message });
      window.dispatchEvent(new Event("kloxy-project"));
      refreshSheets(r.changed, r.gen);
      refreshProject();
    }).catch(error => console.error("follow", error));
  });
}

/** The write-back into the EWF project after saving ran beside the core (event "written"): show what it had to say. */
export async function startWrittenSync() {
  await listen("written", () => {
    void core
      .takeWritten()
      .then((m) => store.set({ message: m || "EWF-Schema geschrieben." }))
      .catch(() => undefined);
  });
}

// Set the default page for commands without a selection.
export async function syncPage() {
  const pg = store.get().page || store.get().pages[0]?.num || 0;
  if (pg) await core.setPage(pg);
}

export const sameRect = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 0.5);

// Selected company folder or the default.
export const savedCompanyDir = (): string => getSettings()?.paths.company_dir ?? "";
export const saveCompanyDir = (dir: string) => {
  void changeSettings({ paths: { company_dir: dir } }).catch(() => undefined);
};
