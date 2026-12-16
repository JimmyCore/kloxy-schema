import type { SymFinding, SymOverview, SymRow } from "../ipcLibrary";
import { Row } from "../../project/PageDialogs";
import { Btn, Note, Section } from "../../project/projectUi";
import { devicesLabel, kindLabel, type EditState } from "../symbolEditLogic";
import { GRAPHIC } from "../symbolKinds";
import { Findings } from "./Findings";
import { GroupPick, KindPick, TypPick } from "./Pickers";
import { PinEditor } from "./PinEditor";
import { PlaceEdit } from "./PlaceEdit";

/** Right column of the library tab: edit form of the selected symbol (own library) or its read-only facts, with the
 * classification and the project use. */
export function SymbolDetail({ ov, sel, ed, setEd, busy, confirm, setConfirm, findings, uses, replaceBy, setReplaceBy, saveEdit, removeSym, copyOf, openDraw, replaceInProject }: {
  ov: SymOverview;
  sel: SymRow;
  ed: EditState;
  setEd: (e: EditState) => void;
  busy: boolean;
  confirm: boolean;
  setConfirm: (c: boolean) => void;
  findings: SymFinding[];
  uses: { id: string; n: number } | null;
  replaceBy: string;
  setReplaceBy: (v: string) => void;
  saveEdit: () => void;
  removeSym: () => void;
  copyOf: (s: SymRow) => void;
  openDraw: (s: SymRow) => void;
  replaceInProject: (old: string, neu: string, lib: string) => void;
}) {
  return (
    <div style={{ borderLeft: "1px solid var(--line)", display: "grid", gap: 8, alignContent: "start", paddingBottom: 8 }}>
      <Section>{sel.id}{ov.editable ? "" : " (nur lesbar)"}</Section>
      {ov.editable ? (
        <>
          <div style={{ display: "grid", gap: 8 }}>
            <Row label="Name"><input className="sg-input" value={ed.name} aria-label="Name" onChange={(e) => setEd({ ...ed, name: e.target.value })} /></Row>
            <Row label="Gruppe"><GroupPick ov={ov} group={ed.group} groupName={ed.groupName} onChange={(g, n) => setEd({ ...ed, group: g, groupName: n })} /></Row>
            <Row label="Art"><KindPick ov={ov} value={ed.kind} onChange={(k) => setEd({ ...ed, kind: k ?? GRAPHIC })} /></Row>
            <Row label="Artikelgruppe"><TypPick ov={ov} value={ed.typ} onChange={(t) => setEd({ ...ed, typ: t })} /></Row>
          </div>
          <Section>Anschlüsse</Section>
          <PinEditor pins={ed.pins} onChange={(pins) => setEd({ ...ed, pins })} />
          <div style={{ display: "flex", gap: 8, padding: "0 var(--form-pad)" }}>
            <Btn primary disabled={busy || !ed.name.trim()} onClick={() => void saveEdit()}>Speichern</Btn>
            <Btn danger={confirm} disabled={busy} onClick={() => (confirm ? void removeSym() : setConfirm(true))} title="Geräte im Schema, die dieses Symbol benutzen, verhindern das Löschen">{confirm ? "Wirklich löschen?" : "Löschen"}</Btn>
            <Btn onClick={() => copyOf(sel)} title="Als neues Symbol der Firmenbibliothek speichern">Kopie</Btn>
          </div>
          {ed.group !== sel.group && <Note>Neue Gruppe = neue Kennung; gesetzte Geräte tauschen.</Note>}
          <div style={{ padding: "0 var(--form-pad)" }}><Btn disabled={busy} onClick={() => void openDraw(sel)} title="Zeichnung und Anschlusspunkte auf der Zeichenfläche bearbeiten (Doppelklick auf die Zeile)">Zeichnung bearbeiten …</Btn></div>
          <div style={{ padding: "0 var(--form-pad)" }}><Findings list={findings} /></div>
          <PlaceEdit id={sel.id} />
        </>
      ) : (
        <>
          <Note>{sel.name}</Note>
          <Note>Art {kindLabel(ov.kinds, sel.kind)}, {sel.pins.length} Anschlüsse{sel.pins.length ? ` (${sel.pins.map((p) => p.name || "·").join(", ")})` : ""}, {sel.fields} Felder</Note>
          <div style={{ padding: "0 var(--form-pad)", display: "flex", gap: 8, flexWrap: "wrap" }}>
            <Btn primary onClick={() => copyOf(sel)} title="Das Symbol bleibt unverändert; die Kopie lässt sich in der Firmenbibliothek ändern">Kopie in Firmenbibliothek …</Btn>
            <Btn disabled={busy} onClick={() => void openDraw(sel)} title="Zeichnung ansehen; geändert wird als neues Symbol gespeichert">Zeichnung ansehen</Btn>
          </div>
          <PlaceEdit id={sel.id} />
        </>
      )}
      {uses?.id === sel.id && uses.n > 0 && (
        <>
          <Section>Im Projekt: {devicesLabel(uses.n)}</Section>
          <div style={{ display: "flex", gap: 8, padding: "0 var(--form-pad)" }}>
            <input className="sg-input sg-mono" style={{ flex: 1 }} value={replaceBy} placeholder="Kennung des neuen Symbols" aria-label="Ersetzen durch" onChange={(e) => setReplaceBy(e.target.value.toUpperCase())} />
            <Btn disabled={busy || !replaceBy.trim() || replaceBy.trim() === sel.id} onClick={() => void replaceInProject(sel.id, replaceBy.trim(), "")} title="Alle Geräte mit diesem Symbol auf das neue umstellen: Kennzeichen, Texte, Typ und Kontakte bleiben; ein Rückgängig-Schritt">Im Projekt ersetzen</Btn>
          </div>
        </>
      )}
    </div>
  );
}
