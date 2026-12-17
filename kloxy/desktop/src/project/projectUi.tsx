// Gemeinsame Bausteine der Projekt-Fenster: Rahmen mit Fusszeile, Nachführen der Oberfläche nach einer Änderung.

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

// Symbole der neuen Befehle (die Tabelle in icons.tsx kennt sie nicht)
Object.assign(ICONS, { "proj.settings": GearSix, "proj.revisions": ClockCounterClockwise, "lists.manage": ListBullets });

/**
 * Fenster mit Kopf, Inhalt (feste Höhe, scrollt) und Fusszeile. Ein Klick daneben schliesst nicht: es gibt Eingaben.
 * `bare`: der Inhalt füllt den Bereich ohne Formular-Abstände (geteiltes Fenster mit Kategorienspalte).
 */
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

export const Btn = ({ children, onClick, primary, disabled, danger, title }: { children: ReactNode; onClick: () => void; primary?: boolean; disabled?: boolean; danger?: boolean; title?: string }) => (
  <button type="button" className={`sg-btn ${primary ? "sg-btn--primary" : danger ? "sg-btn--danger" : "sg-btn--secondary"}`} disabled={disabled} title={title} onClick={onClick}>{children}</button>
);

/** Zeile mit mehrzeiligem Inhalt (Textfeld, Auswahlfelder): Höhe folgt dem Inhalt, Beschriftung oben bündig. */
export const RowAuto = ({ label, children }: { label: string; children: ReactNode }) => (
  <div className="sg-field" style={{ alignItems: "start" }}>
    <label style={{ lineHeight: "var(--form-row)" }}>{label}</label>
    <div style={{ minWidth: 0, paddingTop: 2, paddingBottom: 2 }}>{children}</div>
  </div>
);

/** Überschrift eines Abschnitts: Titel mit Linie bis zum Rand (wie JetBrains). */
export const Section = ({ children }: { children: ReactNode }) => <div className="sg-section">{children}</div>;

/** Hinweistext im Inhalt; `under`: steht unter dem Bedienelement einer Zeile (Spalte der Felder). */
export const Note = ({ children, under, check }: { children: ReactNode; under?: boolean; check?: boolean }) => <div className={`sg-note${under ? " is-under" : check ? " is-check" : ""}`}>{children}</div>;

/** Fehler und Beschäftigt-Zustand einer Aktion; Fehler des Kerns stehen im Fenster, nichts ändert sich dann. */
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

/** Oberfläche nach einer Änderung am Schema nachführen: Flags, Meldung, geänderte Blätter, ggf. neue Blattliste. */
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

/** Der Kern hat nach einem Auftrag verknüpfte Texte nachgeführt (Ereignis „follow“): Blätter neu laden, Meldung zeigen. */
export async function startFollowSync() {
  await listen("follow", () => {
    void core.takeFollow().then((r) => (r ? afterChange(r) : undefined)).catch(() => undefined);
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

/** Das Blatt, auf das sich Befehle ohne Auswahl beziehen, dem Kern melden (Projektdaten: freie Felder dieses Blatts). */
export async function syncPage() {
  const pg = store.get().page || store.get().pages[0]?.num || 0;
  if (pg) await core.setPage(pg);
}

export const sameRect = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 0.5);

/** Gewählter Firmenordner: steht in den Einstellungen (Datei im Nutzerordner) und gilt gleich im Kern. Leer = Vorgabe. */
export const savedCompanyDir = (): string => getSettings()?.paths.company_dir ?? "";
export const saveCompanyDir = (dir: string) => {
  void changeSettings({ paths: { company_dir: dir } }).catch(() => undefined);
};
