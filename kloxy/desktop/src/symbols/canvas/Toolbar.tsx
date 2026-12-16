// Toolbar above the drawing surface: tool choice, field kind, mirror/rotate, undo/redo, delete, fit, grid and pointer position.

import { ArrowClockwise, ArrowUUpLeft, ArrowUUpRight, ArrowsOutSimple, Circle, CircleHalf, Cursor, DotOutline, Egg, FlipHorizontal, LineSegment, Polygon, Rectangle, TextT, Textbox, Trash } from "@phosphor-icons/react";
import type { ComponentType, Ref } from "react";
import type { Tool } from "./canvasLogic";
import type { Turn } from "./geom";
import { fieldKey, fieldOf, type SymField } from "../symbolKinds";

type Icon = ComponentType<{ size?: number; weight?: "regular" | "bold" }>;
const TOOLS: [Tool, Icon, string][] = [
  ["select", Cursor, "Wählen und verschieben (Esc)"],
  ["line", LineSegment, "Linie aufziehen"],
  ["rect", Rectangle, "Rechteck aufziehen"],
  ["oval", Egg, "Oval aufziehen"],
  ["circle", Circle, "Kreis: vom Mittelpunkt aus aufziehen"],
  ["arc", CircleHalf, "Bogen: vom Mittelpunkt aus aufziehen; Anfang und Winkel rechts ändern"],
  ["poly", Polygon, "Vieleck: Punkte klicken; Klick auf den ersten Punkt schliesst, Doppelklick oder Enter beendet offen"],
  ["text", TextT, "Text setzen: klicken, tippen, Enter"],
  ["field", Textbox, "Textfeld setzen (Kennzeichen, Typ …): Art wählen, klicken"],
  ["pin", DotOutline, "Anschlusspunkt setzen: klicken"],
];

export function SymbolToolbar({ tool, onTool, fieldKind, setFieldKind, fieldKinds, turn, canUndo, canRedo, undo, redo, hasSel, remove, fit, snap, setSnap, coord }: {
  tool: Tool;
  onTool: (t: Tool) => void;
  fieldKind: SymField;
  setFieldKind: (k: SymField) => void;
  fieldKinds: [SymField, string][];
  turn: (t: Turn) => void;
  canUndo: boolean;
  canRedo: boolean;
  undo: () => void;
  redo: () => void;
  hasSel: boolean;
  remove: () => void;
  fit: () => void;
  snap: boolean;
  setSnap: (on: boolean) => void;
  coord: Ref<HTMLSpanElement>;
}) {
  return (
    <div style={{ gridColumn: "1 / span 2", display: "flex", gap: 6, alignItems: "center", padding: "0 var(--form-pad) 8px", whiteSpace: "nowrap" }}>
      <div className="sg-seg" role="tablist" aria-label="Werkzeug">
        {TOOLS.map(([k, I, t]) => (
          <button
            key={k}
            type="button"
            role="tab"
            aria-selected={tool === k}
            aria-label={t.split(":")[0]}
            title={t}
            className={`sg-btn sg-btn--icon ${tool === k ? "sg-btn--primary" : "sg-btn--secondary"}`}
            onClick={() => onTool(k)}
          >
            <I size={16} />
          </button>
        ))}
      </div>
      {tool === "field" && (
        <select className="sg-input" style={{ width: 130, flex: "none" }} value={fieldKey(fieldKind)} aria-label="Art des Textfelds" onChange={(e) => setFieldKind(fieldOf(e.target.value))}>
          {fieldKinds.map(([k, l]) => <option key={fieldKey(k)} value={fieldKey(k)}>{l}</option>)}
        </select>
      )}
      <button type="button" className="sg-btn sg-btn--icon" title="Spiegeln: die gewählte Form, sonst alles am Einfügepunkt" aria-label="Spiegeln" onClick={() => turn("mirror")}><FlipHorizontal size={16} /></button>
      <button type="button" className="sg-btn sg-btn--icon" title="Um 90° drehen: die gewählte Form, sonst alles um den Einfügepunkt" aria-label="Drehen" onClick={() => turn("rotate")}><ArrowClockwise size={16} /></button>
      <button type="button" className="sg-btn sg-btn--icon" title="Rückgängig (Strg+Z)" aria-label="Rückgängig" disabled={!canUndo} onClick={undo}><ArrowUUpLeft size={16} /></button>
      <button type="button" className="sg-btn sg-btn--icon" title="Wiederholen (Strg+Y)" aria-label="Wiederholen" disabled={!canRedo} onClick={redo}><ArrowUUpRight size={16} /></button>
      <button type="button" className="sg-btn sg-btn--icon" title="Auswahl löschen (Entf)" aria-label="Auswahl löschen" disabled={!hasSel} onClick={remove}><Trash size={16} /></button>
      <button type="button" className="sg-btn sg-btn--icon" title="Zeichnung einpassen" aria-label="Zeichnung einpassen" onClick={fit}><ArrowsOutSimple size={16} /></button>
      <label className="sg-cb" title="Punkte rasten auf dem 2,5-pt-Raster ein"><input type="checkbox" checked={snap} onChange={(e) => setSnap(e.target.checked)} />Raster</label>
      <span ref={coord} className="sg-muted sg-mono" style={{ marginLeft: "auto", minWidth: 84, textAlign: "right" }} aria-label="Zeigerlage" />
    </div>
  );
}
