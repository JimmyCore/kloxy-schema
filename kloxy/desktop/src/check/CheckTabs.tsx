// Reiter der Prüfungen im unteren Bereich: Standard (Firmenstandard), Texte (Kanaltexte der E/A-Boxen), Rohrnetz und Geräte.
// Die Prüfung läuft im Kern (`kxcore::{standard, checks}`); hier stehen die Befundlisten mit Knöpfen. Ein Klick auf einen
// Befund springt ins Blatt und wählt die Objekte. Hat sich das Schema seither geändert, ist die Liste „alt“ und
// Korrigieren ist gesperrt, bis neu geprüft wurde.

import { Info, Warning, WarningOctagon } from "@phosphor-icons/react";
import { fixFindings, runDevices, runPipes, runStd, runTexts, showFinding } from "../commands/check";
import type { Finding } from "./ipc";
import { useCheckUi } from "../sheet";
import { useUi, type Workspace } from "../state";
import { openPanel } from "../shell/panels/index";

export type CheckTabId = "standard" | "texte" | "rohrnetz" | "geraetecheck";

export interface CheckTab {
  id: CheckTabId;
  label: string;
}

const STD: CheckTab = { id: "standard", label: "Standard" };
const TEXTE: CheckTab = { id: "texte", label: "Texte" };
const ROHR: CheckTab = { id: "rohrnetz", label: "Rohrnetz" };
const GERAETE: CheckTab = { id: "geraetecheck", label: "Geräte" };

/** Zusätzliche Reiter je Arbeitsbereich (hinter den vorhandenen). */
export const CHECK_TABS: Record<Workspace, CheckTab[]> = {
  elektro: [STD, TEXTE, ROHR, GERAETE],
  prinzip: [ROHR, STD, TEXTE],
  sps: [TEXTE],
};

export const isCheckTab = (id: string): id is CheckTabId => id === "standard" || id === "texte" || id === "rohrnetz" || id === "geraetecheck";

/** Zahl der Befunde im Reiter (leer, solange nicht geprüft). */
export function CheckTabCount({ id }: { id: CheckTabId }) {
  const n = useCheckUi((s) => (id === "standard" ? s.std?.findings.length : id === "texte" ? s.texts?.items.length : id === "rohrnetz" ? s.pipes?.items.length : s.devices?.items.length));
  return n ? <span className="count">{n}</span> : null;
}

const SEV = { fehler: "Fehler", warnung: "Warnung", hinweis: "Hinweis" } as const;

/** Befunde mit Form: Achteck = Fehler, Dreieck = Warnung, i = Hinweis. */
function SevIcon({ s }: { s: Finding["severity"] }) {
  const a = { size: 14, "aria-label": SEV[s], style: { flex: "none", color: s === "fehler" ? "var(--danger)" : "var(--ink)" } } as const;
  return s === "fehler" ? <WarningOctagon {...a} weight="fill" /> : s === "warnung" ? <Warning {...a} /> : <Info {...a} />;
}

const Muted = ({ children }: { children: React.ReactNode }) => <div className="sg-muted" style={{ padding: "12px", lineHeight: "18px" }}>{children}</div>;

const Bar = ({ children }: { children: React.ReactNode }) => (
  <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "4px 12px", position: "sticky", top: 0, background: "var(--surface-1)", zIndex: 1, flexWrap: "wrap" }}>{children}</div>
);

const Button = ({ children, onClick, disabled, primary, title }: { children: React.ReactNode; onClick: () => void; disabled?: boolean; primary?: boolean; title?: string }) => (
  <button type="button" className={`sg-btn ${primary ? "sg-btn--primary" : "sg-btn--secondary"}`} disabled={disabled} title={title} onClick={onClick}>{children}</button>
);

function Table({ items, stale, onFix }: { items: Finding[]; stale: boolean; onFix?: (idx: number) => void }) {
  return (
    <table className="sg-table">
      <thead>
        <tr><th style={{ width: 28 }} /><th style={{ width: 130 }}>Regel</th><th>Befund</th><th style={{ width: 60 }}>Blatt</th>{onFix && <th style={{ width: 120 }} />}</tr>
      </thead>
      <tbody>
        {items.map((f) => (
          <tr key={f.idx} style={{ cursor: f.page > 0 ? "pointer" : "default", opacity: stale ? 0.55 : 1 }} onClick={() => showFinding(f)}>
            <td><SevIcon s={f.severity} /></td>
            <td className="sg-muted">{f.rule}</td>
            <td style={{ userSelect: "text", whiteSpace: "normal" }}>{f.text}</td>
            <td className="mono sg-muted">{f.page > 0 ? f.page : "–"}</td>
            {onFix && (
              <td>
                {f.fix && (
                  <button type="button" className="sg-btn sg-btn--secondary" disabled={stale} title="Nur diesen Befund korrigieren (ein Rückgängig-Schritt)" onClick={(e) => { e.stopPropagation(); onFix(f.idx); }}>{f.fix}</button>
                )}
              </td>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

const Stale = () => <span style={{ color: "var(--ink)" }}>veraltet</span>;

function StandardTab() {
  const run = useCheckUi((s) => s.std);
  const stale = useCheckUi((s) => s.stale.std);
  const busy = useCheckUi((s) => s.busy.std);
  const error = useCheckUi((s) => s.error.std);
  const ready = useUi((s) => s.pages.length > 0);
  if (!ready) return <Muted>Kein Schema geöffnet</Muted>;
  const info = run?.info;
  const behind = info && info.checked_with > 0 && info.checked_with < info.version;
  return (
    <>
      <Bar>
        <Button primary onClick={() => void runStd()} disabled={busy}>Standard prüfen</Button>
        <Button onClick={() => openPanel("check.standard.rules")} title="Regeln des Firmenstandards">Regeln …</Button>
        <Button onClick={() => openPanel("check.pipeline.edit")} title="Prüfablauf der Firma und des Projekts bearbeiten">Prüfablauf …</Button>
        {run && run.fixable > 0 && (
          <Button onClick={() => void fixFindings("std")} disabled={stale || busy} title="Ein Rückgängig-Schritt; Kennbuchstaben nur einzeln">{run.fixable} Befunde korrigieren</Button>
        )}
        <span className="sg-muted" style={{ flex: 1, minWidth: 120 }}>
          {info?.exists ? `${info.name}, Version ${info.version}${behind ? ` (geprüft mit ${info.checked_with})` : ""}` : ""}
          {run && run.by_rule.length > 0 && `: ${run.by_rule.map(([r, n]) => `${n} ${r}`).join(", ")}`}
          {stale && <>, <Stale /></>}
        </span>
      </Bar>
      {error && <div style={{ padding: "4px 12px", color: "var(--danger)", userSelect: "text" }}>{error}</div>}
      {run && !run.info.exists && <Muted>Kein Firmenstandard angelegt</Muted>}
      {run && run.info.exists && run.findings.length === 0 && <Muted>Keine Befunde</Muted>}
      {run && run.findings.length > 0 && <Table items={run.findings} stale={stale} onFix={(i) => void fixFindings("std", i)} />}
    </>
  );
}

function TextsTab() {
  const res = useCheckUi((s) => s.texts);
  const stale = useCheckUi((s) => s.stale.texts);
  const busy = useCheckUi((s) => s.busy.texts);
  const error = useCheckUi((s) => s.error.texts);
  const ready = useUi((s) => s.pages.length > 0);
  if (!ready) return <Muted>Kein Schema geöffnet</Muted>;
  const fixable = res?.items.filter((f) => f.fix).length ?? 0;
  return (
    <>
      <Bar>
        <Button primary onClick={() => void runTexts()} disabled={busy}>Texte prüfen</Button>
        {fixable > 0 && <Button onClick={() => void fixFindings("texts")} disabled={stale || busy} title="Texte der E/A-Boxen nachführen (ein Rückgängig-Schritt)">{fixable} Texte korrigieren</Button>}
        <span className="sg-muted" style={{ flex: 1, minWidth: 120 }}>
          {res ? res.note || `${res.items.length} Befunde` : ""}
          {stale && <>, <Stale /></>}
        </span>
      </Bar>
      {error && <div style={{ padding: "4px 12px", color: "var(--danger)", userSelect: "text" }}>{error}</div>}
      {res && res.items.length === 0 && !res.note && <Muted>Keine Befunde</Muted>}
      {res && res.items.length > 0 && <Table items={res.items} stale={stale} onFix={(i) => void fixFindings("texts", i)} />}
    </>
  );
}

function PipesTab() {
  const res = useCheckUi((s) => s.pipes);
  const stale = useCheckUi((s) => s.stale.pipes);
  const busy = useCheckUi((s) => s.busy.pipes);
  const error = useCheckUi((s) => s.error.pipes);
  const ready = useUi((s) => s.pages.length > 0);
  if (!ready) return <Muted>Kein Schema geöffnet</Muted>;
  return (
    <>
      <Bar>
        <Button primary onClick={() => void runPipes()} disabled={busy}>Rohrnetz prüfen</Button>
        <span className="sg-muted" style={{ flex: 1, minWidth: 120 }}>
          {res ? res.note || `${res.items.length} Befunde` : ""}
          {stale && <>, <Stale /></>}
        </span>
      </Bar>
      {error && <div style={{ padding: "4px 12px", color: "var(--danger)", userSelect: "text" }}>{error}</div>}
      {res && res.items.length === 0 && !res.note && <Muted>Keine Befunde</Muted>}
      {res && res.items.length > 0 && <Table items={res.items} stale={stale} />}
    </>
  );
}

function DevicesTab() {
  const res = useCheckUi((s) => s.devices);
  const stale = useCheckUi((s) => s.stale.devices);
  const busy = useCheckUi((s) => s.busy.devices);
  const error = useCheckUi((s) => s.error.devices);
  const ready = useUi((s) => s.pages.length > 0);
  if (!ready) return <Muted>Kein Schema geöffnet</Muted>;
  return (
    <>
      <Bar>
        <Button primary onClick={() => void runDevices()} disabled={busy}>Geräte prüfen</Button>
        <span className="sg-muted" style={{ flex: 1, minWidth: 120 }}>
          {res ? res.note || `${res.items.length} Befunde` : ""}
          {stale && <>, <Stale /></>}
        </span>
      </Bar>
      {error && <div style={{ padding: "4px 12px", color: "var(--danger)", userSelect: "text" }}>{error}</div>}
      {res && res.items.length === 0 && !res.note && <Muted>Keine Befunde</Muted>}
      {res && res.items.length > 0 && <Table items={res.items} stale={stale} />}
    </>
  );
}

/** Inhalt eines Prüfreiters. */
export function CheckTabBody({ id }: { id: CheckTabId }) {
  return id === "standard" ? <StandardTab /> : id === "texte" ? <TextsTab /> : id === "rohrnetz" ? <PipesTab /> : <DevicesTab />;
}

