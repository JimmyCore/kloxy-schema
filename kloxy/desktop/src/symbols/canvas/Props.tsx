// Eigenschaften der Auswahl im Symbol-Editor (rechte Spalte der Zeichenfläche).

import { useState, type ReactNode } from "react";
import type { DrawField, Pin } from "../ipcLibrary";
import type { Doc, Sel } from "./doc";
import { fmt, shapeLabel, toNum } from "./geom";
import { fieldKey, fieldOf, fieldShort, type SymField } from "../symbolKinds";

const WIDTHS = [0.25, 0.5, 1, 1.5, 2, 3];

function NumField({ value, onChange, label, w }: { value: number; onChange: (n: number) => void; label: string; w?: number }) {
  const [txt, setTxt] = useState<string | null>(null);
  return (
    <input
      className="sg-input sg-mono"
      style={w ? { width: w } : undefined}
      value={txt ?? fmt(value)}
      inputMode="decimal"
      aria-label={label}
      onChange={(e) => {
        setTxt(e.target.value);
        const n = toNum(e.target.value);
        if (n !== null) onChange(n);
      }}
      onBlur={() => setTxt(null)}
    />
  );
}

const Pair = ({ a, b }: { a: ReactNode; b?: ReactNode }) => <div style={{ display: "grid", gridTemplateColumns: "20px 1fr 20px 1fr", gap: 6, alignItems: "center" }}>{a}{b}</div>;
const Lbl = ({ children }: { children: ReactNode }) => <span className="sg-muted sg-mono" style={{ fontSize: 11 }}>{children}</span>;
const Head = ({ children }: { children: ReactNode }) => <div className="sg-muted" style={{ fontWeight: 600, fontSize: 11, textTransform: "uppercase", letterSpacing: ".04em" }}>{children}</div>;

export interface Pen {
  width: number;
  dashed: boolean;
  filled: boolean;
}

interface Props {
  doc: Doc;
  sel: Sel;
  /** Text fields on offer and their names (`tag`, "Kennzeichen") */
  fieldKinds: [SymField, string][];
  /** Stift für neue Formen */
  pen: Pen;
  setPenField: (patch: Partial<Pen>) => void;
  setNum: (idx: number, v: number, key: string) => void;
  setText: (text: string, size: number) => void;
  editPin: (patch: Partial<Pin>, key: string) => void;
  editField: (patch: Partial<DrawField>, key: string) => void;
  /** Vieleck schliessen oder öffnen */
  setPoly: (closed: boolean) => void;
  remove: () => void;
  /** Angaben zum Symbol (Art, Artikelgruppe, Prüfung), wenn nichts gewählt ist */
  aside?: ReactNode;
}

export function SymbolProps({ doc, sel, fieldKinds, pen, setPenField, setNum, setText, editPin, editField, setPoly, remove, aside }: Props) {
  const shape = sel?.t === "shape" ? doc.shapes[sel.i] : undefined;
  const pin = sel?.t === "pin" ? doc.pins[sel.i] : undefined;
  const field = sel?.t === "field" ? doc.fields[sel.i] : undefined;
  const n = shape?.nums ?? [];
  const penShown = shape ? { width: shape.width, dashed: shape.dashed, filled: shape.filled } : pen;
  const penEditable = !shape || ["line", "rect", "oval", "poly", "arc"].includes(shape.kind);
  const fillable = !shape || shape.kind === "rect" || shape.kind === "oval" || (shape.kind === "poly" && shape.closed);
  const fr = field?.rect ?? [0, 0, 0, 0];
  const setRect = (i: number, v: number) => field && editField({ rect: fr.map((x, k) => (k === i ? v : x)) as DrawField["rect"] }, `fr${i}`);
  const widths = WIDTHS.includes(penShown.width) ? WIDTHS : [...WIDTHS, penShown.width].sort((a, b) => a - b);
  return (
    <div style={{ borderLeft: "1px solid var(--line)", borderTop: "1px solid var(--line)", borderBottom: "1px solid var(--line)", padding: "8px 12px", display: "grid", gap: 8, alignContent: "start", overflow: "auto", minHeight: 0 }}>
      <Head>{shape ? shapeLabel(shape) : pin ? `Anschluss ${sel!.i + 1}` : field ? "Textfeld" : "Symbol"}</Head>
      {!shape && !pin && !field && (
        <>
          {aside}
          <div className="sg-muted">{doc.shapes.length} Formen, {doc.pins.length} Anschlüsse, {doc.fields.length} Textfelder</div>
        </>
      )}
      {shape?.kind === "line" && (
        <>
          <Pair a={<Lbl>x1</Lbl>} b={<><NumField label="x1" value={n[0]} onChange={(v) => setNum(0, v, "n")} /><Lbl>y1</Lbl><NumField label="y1" value={n[1]} onChange={(v) => setNum(1, v, "n")} /></>} />
          <Pair a={<Lbl>x2</Lbl>} b={<><NumField label="x2" value={n[2]} onChange={(v) => setNum(2, v, "n")} /><Lbl>y2</Lbl><NumField label="y2" value={n[3]} onChange={(v) => setNum(3, v, "n")} /></>} />
        </>
      )}
      {shape && (shape.kind === "rect" || shape.kind === "oval") && (
        <>
          <Pair a={<Lbl>x</Lbl>} b={<><NumField label="x" value={n[0]} onChange={(v) => setNum(0, v, "n")} /><Lbl>y</Lbl><NumField label="y" value={n[1]} onChange={(v) => setNum(1, v, "n")} /></>} />
          <Pair a={<Lbl>B</Lbl>} b={<><NumField label="Breite" value={n[2]} onChange={(v) => setNum(2, Math.max(0, v), "n")} /><Lbl>H</Lbl><NumField label="Höhe" value={n[3]} onChange={(v) => setNum(3, Math.max(0, v), "n")} /></>} />
        </>
      )}
      {shape?.kind === "text" && (
        <>
          <input className="sg-input" value={shape.text} aria-label="Text" onChange={(e) => setText(e.target.value, shape.size || 12)} />
          <Pair a={<Lbl>x</Lbl>} b={<><NumField label="x" value={n[0]} onChange={(v) => setNum(0, v, "n")} /><Lbl>y</Lbl><NumField label="y" value={n[1]} onChange={(v) => setNum(1, v, "n")} /></>} />
          <Pair a={<Lbl>pt</Lbl>} b={<NumField label="Schriftgrösse" value={shape.size || 12} onChange={(v) => v > 0 && setText(shape.text, v)} />} />
        </>
      )}
      {shape?.kind === "arc" && (
        <>
          <Pair a={<Lbl>x</Lbl>} b={<><NumField label="x" value={n[0]} onChange={(v) => setNum(0, v, "n")} /><Lbl>y</Lbl><NumField label="y" value={n[1]} onChange={(v) => setNum(1, v, "n")} /></>} />
          <Pair a={<Lbl>B</Lbl>} b={<><NumField label="Breite" value={n[2]} onChange={(v) => setNum(2, Math.max(0.5, v), "n")} /><Lbl>H</Lbl><NumField label="Höhe" value={n[3]} onChange={(v) => setNum(3, Math.max(0.5, v), "n")} /></>} />
          <Pair a={<Lbl>ab</Lbl>} b={<><NumField label="Anfang in Grad (0 = oben)" value={n[4]} onChange={(v) => setNum(4, v, "n")} /><Lbl>°</Lbl><NumField label="Winkel in Grad" value={n[5]} onChange={(v) => setNum(5, v, "n")} /></>} />
        </>
      )}
      {shape?.kind === "poly" && (
        <>
          <div className="sg-muted">{shape.pts.length} Punkte</div>
          <label className="sg-cb"><input type="checkbox" checked={shape.closed} onChange={(e) => setPoly(e.target.checked)} />geschlossen</label>
        </>
      )}
      {shape?.kind === "other" && <div className="sg-muted">Nur verschieben und löschen</div>}
      {field && (
        <>
          <select className="sg-input" value={fieldKey(field.field)} aria-label="Art des Textfelds" onChange={(e) => editField({ field: fieldOf(e.target.value) }, "fkind")}>
            {fieldKinds.some(([k]) => fieldKey(k) === fieldKey(field.field)) ? null : <option value={fieldKey(field.field)}>{fieldShort(field.field)}</option>}
            {fieldKinds.map(([k, l]) => <option key={fieldKey(k)} value={fieldKey(k)}>{l}</option>)}
          </select>
          <Pair a={<Lbl>x</Lbl>} b={<><NumField label="x" value={fr[0]} onChange={(v) => setRect(0, v)} /><Lbl>y</Lbl><NumField label="y" value={fr[1]} onChange={(v) => setRect(1, v)} /></>} />
          <Pair a={<Lbl>B</Lbl>} b={<><NumField label="Breite" value={fr[2]} onChange={(v) => setRect(2, Math.max(1, v))} /><Lbl>pt</Lbl><NumField label="Schriftgrösse" value={field.size} onChange={(v) => v > 0 && editField({ size: v, rect: [fr[0], fr[1], fr[2], Math.ceil(v)] }, "fsize")} /></>} />
        </>
      )}
      {pin && (
        <>
          <input className="sg-input" value={pin.name} aria-label="Name des Anschlusses" placeholder="Name" onChange={(e) => editPin({ name: e.target.value }, "pinname")} />
          <Pair a={<Lbl>x</Lbl>} b={<><NumField label="x" value={pin.x} onChange={(v) => editPin({ x: v }, "pinx")} /><Lbl>y</Lbl><NumField label="y" value={pin.y} onChange={(v) => editPin({ y: v }, "piny")} /></>} />
        </>
      )}
      {!pin && shape?.kind !== "text" && (!shape || penEditable) && (
        <>
          <Head>{shape ? "Linie" : "Neue Formen"}</Head>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6, alignItems: "center" }}>
            <select className="sg-input" value={penShown.width} aria-label="Linienbreite" onChange={(e) => setPenField({ width: Number(e.target.value) })}>
              {widths.map((w) => <option key={w} value={w}>{fmt(w)} pt</option>)}
            </select>
            <label className="sg-cb"><input type="checkbox" checked={penShown.dashed} onChange={(e) => setPenField({ dashed: e.target.checked })} />gestrichelt</label>
            {fillable && <label className="sg-cb"><input type="checkbox" checked={penShown.filled} onChange={(e) => setPenField({ filled: e.target.checked })} />gefüllt</label>}
          </div>
        </>
      )}
      {(shape || pin || field) && <button type="button" className="sg-btn sg-btn--secondary" onClick={remove}>Löschen</button>}
    </div>
  );
}
