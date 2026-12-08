// Zeichnung eines Symbols im Editor mit Rückgängig (Hook `useSymbolDoc`).

import { useMemo, useRef, useState } from "react";
import type { DrawField, DrawShape, Pin, SymDraw } from "../../../ipc_catalog";

export interface Doc {
  shapes: DrawShape[];
  pins: Pin[];
  /** Textfelder (Kennzeichen, Typ …) */
  fields: DrawField[];
}
export type Sel = { t: "shape" | "pin" | "field"; i: number } | null;

const EMPTY: Doc = { shapes: [], pins: [], fields: [] };

export const cloneShape = (s: DrawShape): DrawShape => ({ ...s, nums: [...s.nums], pts: s.pts.map((p) => [p[0], p[1]] as [number, number]) });
const cloneDoc = (d: { shapes: DrawShape[]; pins: Pin[]; fields: DrawField[] }): Doc => ({
  shapes: d.shapes.map(cloneShape),
  pins: d.pins.map((p) => ({ ...p })),
  fields: d.fields.map((f) => ({ ...f, rect: [...f.rect] as DrawField["rect"] })),
});

/** Zeichnung eines Symbols im Editor: Stand, Rückgängig-Schritte, Auswahl. Ohne Symbol (`load(null)`) eine leere Zeichnung. */
export function useSymbolDoc() {
  const [src, setSrc] = useState<SymDraw | null>(null);
  const [doc, setDoc] = useState<Doc>(EMPTY);
  const [undo, setUndo] = useState<Doc[]>([]);
  const [redo, setRedo] = useState<Doc[]>([]);
  const [sel, setSel] = useState<Sel>(null);
  const [fitKey, setFitKey] = useState(0);
  const ref = useRef(doc);
  ref.current = doc;
  const last = useRef({ key: "", at: 0 });

  const set = (d: Doc) => {
    ref.current = d;
    setDoc(d);
  };
  return {
    src,
    doc,
    sel,
    setSel,
    fitKey,
    canUndo: undo.length > 0,
    canRedo: redo.length > 0,
    /** Symbol laden (oder leere Zeichnung); setzt Rückgängig und Auswahl zurück */
    load(d: SymDraw | null) {
      setSrc(d);
      set(d ? cloneDoc(d) : EMPTY);
      setUndo([]);
      setRedo([]);
      setSel(null);
      setFitKey((k) => k + 1);
    },
    /** Änderung mit einem Rückgängig-Schritt. `key`: gleiche Eingaben kurz nacheinander (Tippen) zählen als ein Schritt. */
    commit(next: Doc, key = "") {
      const now = Date.now();
      const same = key !== "" && last.current.key === key && now - last.current.at < 800;
      last.current = { key, at: now };
      if (!same) {
        const before = ref.current;
        setUndo((u) => [...u.slice(-99), before]);
        setRedo([]);
      }
      set(next);
    },
    /** Zwischenstand beim Ziehen, ohne Rückgängig-Schritt */
    live: set,
    /** Rückgängig-Schritt nachträglich setzen (nach dem Ziehen): `before` ist der Stand vor dem Ziehen */
    mark(before: Doc) {
      last.current = { key: "", at: 0 };
      setUndo((u) => [...u.slice(-99), before]);
      setRedo([]);
    },
    undo() {
      if (!undo.length) return;
      const prev = undo[undo.length - 1];
      setUndo(undo.slice(0, -1));
      setRedo([...redo, ref.current]);
      set(prev);
      setSel(null);
      last.current = { key: "", at: 0 };
    },
    redo() {
      if (!redo.length) return;
      const next = redo[redo.length - 1];
      setRedo(redo.slice(0, -1));
      setUndo([...undo, ref.current]);
      set(next);
      setSel(null);
      last.current = { key: "", at: 0 };
    },
    /** Formen gegenüber dem geladenen Symbol geändert (nur dann wird die Zeichnung mitgeschrieben) */
    shapesDirty: useMemo(() => JSON.stringify(doc.shapes) !== JSON.stringify(src?.shapes ?? []), [doc.shapes, src]),
    pinsDirty: useMemo(() => JSON.stringify(doc.pins) !== JSON.stringify(src?.pins ?? []), [doc.pins, src]),
    fieldsDirty: useMemo(() => JSON.stringify(doc.fields) !== JSON.stringify(src?.fields ?? []), [doc.fields, src]),
  };
}
export type SymbolDocModel = ReturnType<typeof useSymbolDoc>;
