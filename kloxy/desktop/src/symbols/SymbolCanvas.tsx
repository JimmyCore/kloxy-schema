// Drawing surface of the symbol editor (window "Symbol-Editor", tab "Zeichnen"). Shows the drawing of a symbol (lines,
// rectangles, ovals, circles, arcs, polygons, texts; curves as polylines), the connection points and the text fields.
// Select, move, drag out, place fields and connection points, mirror, rotate, delete, undo only apply in the editor;
// saving goes through `sym.edit` / `sym.save` (`draw`, `field_boxes`). Coordinates as in the symbol: pt, origin = insertion
// point, y up. The decisions (hits, moves, shapes, keys) are in `canvas/canvasLogic.ts`.

import { useEffect, useRef, useState, type ReactNode, type KeyboardEvent as RKeyEvent, type PointerEvent as RPointerEvent } from "react";
import type { DrawField, DrawShape, Pin } from "./ipcLibrary";
import type { SymField } from "./symbolKinds";
import type { Doc, Sel, SymbolDocModel } from "./canvas/doc";
import { anchorOfSel, escapeCancels, fitView, hitAny, hitHandle, keyAction, mapShapeAt, moveSel, panView, patchFieldAt, patchPinAt, penPatch, polyClick, polyShape, removeSel, retext, setClosed, setShapeNum, snapMove, snapPoint, spanShape, textShape, turnDoc, withNewField, withNewPin, withPen, worldPoint, zoomView, type Span, type Tool } from "./canvas/canvasLogic";
import { boundsOf, type View } from "./canvas/draw";
import { dragHandle, fmt, type P, type Turn } from "./canvas/geom";
import { paintSymbol } from "./canvas/paintSymbol";
import { SymbolProps } from "./canvas/Props";
import { TextEntry } from "./canvas/TextEntry";
import { SymbolToolbar } from "./canvas/Toolbar";

export { useSymbolDoc } from "./canvas/doc";
export type { SymbolDocModel } from "./canvas/doc";

export type { Tool };

type Drag =
  | { k: "pan"; x: number; y: number; ox: number; oy: number }
  | { k: "move"; start: Doc; sel: NonNullable<Sel>; p0: P; anchor: P; moved: boolean }
  | { k: "handle"; start: Doc; i: number; h: number; moved: boolean }
  | { k: "create"; tool: Span; a: P; b: P };

// ---------------------------------------------------------------- Surface

/** Drawing surface with toolbar and the properties of the selection. Fills the height of the window content. */
export function SymbolCanvas({ model, height, fieldKinds, aside }: { model: SymbolDocModel; height: string; fieldKinds: [SymField, string][]; aside?: ReactNode }) {
  const { doc, sel, setSel, src } = model;
  const wrap = useRef<HTMLDivElement>(null);
  const cv = useRef<HTMLCanvasElement>(null);
  const coord = useRef<HTMLSpanElement>(null);
  const [size, setSize] = useState<[number, number]>([0, 0]);
  const [view, setView] = useState<View>({ zoom: 4, ox: 200, oy: 150 });
  const [tool, setTool] = useState<Tool>("select");
  const [snap, setSnap] = useState(true);
  const [pen, setPen] = useState({ width: 1, dashed: false, filled: false });
  const [preview, setPreview] = useState<{ tool: Span; a: P; b: P } | null>(null);
  // polygon being drawn: the points set so far and the pointer
  const [poly, setPoly] = useState<{ pts: P[]; at: P } | null>(null);
  const [fieldKind, setFieldKind] = useState<SymField>("tag");
  const [textAt, setTextAt] = useState<P | null>(null);
  const [textVal, setTextVal] = useState("");
  // state of the text entry for the handlers (the input and the pointer trigger each other)
  const textRef = useRef<{ at: P; val: string } | null>(null);
  const drag = useRef<Drag | null>(null);
  const space = useRef(false);
  const fields = doc.fields;
  const ports = src?.ports ?? [];

  // size of the surface
  useEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize([el.clientWidth, el.clientHeight]));
    ro.observe(el);
    setSize([el.clientWidth, el.clientHeight]);
    return () => ro.disconnect();
  }, []);

  const fit = () => {
    const v = fitView(size, boundsOf(doc, src?.frame ?? null, doc.fields));
    if (v) setView(v);
  };
  // fit after a symbol is loaded
  useEffect(() => {
    fit();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [model.fitKey, size[0] > 0 && size[1] > 0]);

  // image
  useEffect(() => {
    const c = cv.current;
    if (!c || size[0] < 10) return;
    paintSymbol(c, { doc, sel, view, size, ports, preview, poly, pen });
  }, [doc, sel, view, size, preview, poly, pen, fields, ports]);

  // ------------------------------------------------------------ Pointer
  const world = (e: { clientX: number; clientY: number }): P => {
    const r = cv.current!.getBoundingClientRect();
    return worldPoint(view, r.left, r.top, e.clientX, e.clientY);
  };
  const snapP = (p: P): P => snapPoint(p, snap);

  const onDown = (e: RPointerEvent<HTMLCanvasElement>) => {
    if (textRef.current) {
      commitText();
      return;
    }
    wrap.current?.focus();
    const c = cv.current!;
    c.setPointerCapture(e.pointerId);
    const p = world(e);
    if (e.button === 1 || e.button === 2 || space.current) {
      drag.current = { k: "pan", x: e.clientX, y: e.clientY, ox: view.ox, oy: view.oy };
      return;
    }
    if (e.button !== 0) return;
    if (tool === "select") {
      const h = hitHandle(doc, sel, p, view.zoom);
      if (h >= 0) {
        drag.current = { k: "handle", start: doc, i: sel!.i, h, moved: false };
        return;
      }
      const hit = hitAny(doc, p, view.zoom);
      if (hit) {
        setSel(hit);
        drag.current = { k: "move", start: doc, sel: hit, p0: p, anchor: anchorOfSel(doc, hit), moved: false };
      } else {
        setSel(null);
        drag.current = { k: "pan", x: e.clientX, y: e.clientY, ox: view.ox, oy: view.oy };
      }
    } else if (tool === "line" || tool === "rect" || tool === "oval" || tool === "circle" || tool === "arc") {
      const a = snapP(p);
      drag.current = { k: "create", tool, a, b: a };
      setPreview({ tool, a, b: a });
    } else if (tool === "poly") {
      const q = snapP(p);
      const pts = poly?.pts ?? [];
      const act = polyClick(pts, q, e.detail, view.zoom);
      if (act === "close") finishPoly(true);
      else if (act === "finish") finishPoly(false);
      else setPoly({ pts: [...pts, q], at: q });
    } else if (tool === "field") {
      const q = snapP(p);
      model.commit(withNewField(doc, fieldKind, q));
      setSel({ t: "field", i: doc.fields.length });
      setTool("select");
    } else if (tool === "text") {
      const at = snapP(p);
      textRef.current = { at, val: "" };
      setTextAt(at);
      setTextVal("");
    } else if (tool === "pin") {
      const q = snapP(p);
      model.commit(withNewPin(doc, q));
      setSel({ t: "pin", i: doc.pins.length });
    }
  };

  const onMove = (e: RPointerEvent<HTMLCanvasElement>) => {
    const p = world(e);
    const sp = snapP(p);
    if (coord.current) coord.current.textContent = `${fmt(sp[0])} | ${fmt(sp[1])}`;
    if (poly && (poly.at[0] !== sp[0] || poly.at[1] !== sp[1])) setPoly({ ...poly, at: sp });
    const d = drag.current;
    if (!d) {
      cv.current!.style.cursor = tool !== "select" ? "crosshair" : hitHandle(doc, sel, p, view.zoom) >= 0 ? "nwse-resize" : hitAny(doc, p, view.zoom) ? "move" : "default";
      return;
    }
    if (d.k === "pan") {
      setView(panView(view, d, e.clientX, e.clientY));
    } else if (d.k === "move") {
      const [dx, dy] = snapMove(d.anchor, p, d.p0, snap);
      if (dx === 0 && dy === 0 && !d.moved) return;
      d.moved = true;
      model.live(moveSel(d.start, d.sel, dx, dy));
    } else if (d.k === "handle") {
      d.moved = true;
      model.live({ ...d.start, shapes: d.start.shapes.map((q, i) => (i === d.i ? dragHandle(q, d.h, sp) : q)) });
    } else if (d.k === "create") {
      d.b = sp;
      setPreview({ tool: d.tool, a: d.a, b: sp });
    }
  };

  const onUp = () => {
    const d = drag.current;
    drag.current = null;
    if (!d) return;
    if ((d.k === "move" || d.k === "handle") && d.moved) model.mark(d.start);
    if (d.k === "create") {
      setPreview(null);
      const made = spanShape(d.tool, d.a, d.b);
      if (!made) return;
      const s = withPen(made, pen);
      model.commit({ ...doc, shapes: [...doc.shapes, s] });
      setSel({ t: "shape", i: doc.shapes.length });
      setTool("select");
    }
  };

  /** Takes over the polygon (`closed`: with the closing edge, otherwise an open polyline). */
  const finishPoly = (closed: boolean) => {
    const pts = poly?.pts ?? [];
    setPoly(null);
    if (pts.length < 2) return;
    const s = polyShape(pts, closed, pen);
    model.commit({ ...doc, shapes: [...doc.shapes, s] });
    setSel({ t: "shape", i: doc.shapes.length });
    setTool("select");
  };

  const commitText = () => {
    const cur = textRef.current;
    textRef.current = null;
    setTextAt(null);
    const at = cur?.at;
    const t = cur?.val.trim();
    if (!at || !t) return;
    model.commit({ ...doc, shapes: [...doc.shapes, textShape(at, t)] });
    setSel({ t: "shape", i: doc.shapes.length });
    setTool("select");
  };

  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    const r = cv.current!.getBoundingClientRect();
    const mx = e.clientX - r.left;
    const my = e.clientY - r.top;
    setView(zoomView(view, mx, my, e.deltaY));
  };
  // `wheel` must be non-passive so that the page does not scroll along
  useEffect(() => {
    const c = cv.current;
    if (!c) return;
    c.addEventListener("wheel", onWheel, { passive: false });
    return () => c.removeEventListener("wheel", onWheel);
  });

  // ------------------------------------------------------------ Editing
  const remove = () => {
    if (!sel) return;
    model.commit(removeSel(doc, sel));
    setSel(null);
  };
  /** Mirror or rotate: a selected shape around its centre, otherwise the whole drawing around the insertion point. */
  const turn = (t: Turn) => model.commit(turnDoc(doc, sel, t));
  const editField = (patch: Partial<DrawField>, key: string) => {
    if (sel?.t !== "field") return;
    model.commit(patchFieldAt(doc, sel.i, patch), key);
  };
  const editShape = (fn: (s: DrawShape) => DrawShape, key: string) => {
    if (sel?.t !== "shape") return;
    model.commit(mapShapeAt(doc, sel.i, fn), key);
  };
  const editPin = (patch: Partial<Pin>, key: string) => {
    if (sel?.t !== "pin") return;
    model.commit(patchPinAt(doc, sel.i, patch), key);
  };
  const setNum = (idx: number, v: number, key: string) => editShape((s) => setShapeNum(s, idx, v), `${key}${idx}`);
  const setPenField = (patch: Partial<typeof pen>) => {
    setPen({ ...pen, ...patch });
    if (sel?.t === "shape") editShape((s) => penPatch(s, patch), `pen${Object.keys(patch)[0]}`);
  };
  const setText = (text: string, size: number) => editShape((s) => retext(s, text, size), "text");

  const onKey = (e: RKeyEvent) => {
    const t = e.target as HTMLElement;
    if (t.closest("input, textarea, select")) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const a = keyAction(e.key, ctrl, e.shiftKey, !!sel, !!poly);
    if (!a) return;
    if (a.k === "undo") model.undo();
    else if (a.k === "redo") model.redo();
    else if (a.k === "finishPoly") finishPoly(false);
    else if (a.k === "remove") remove();
    else if (a.k === "escape") {
      if (!escapeCancels(tool, !!sel, !!textAt, !!poly)) return; // otherwise Esc closes the window
      setPoly(null);
      setTool("select");
      setSel(null);
      textRef.current = null;
      setTextAt(null);
      setPreview(null);
      drag.current = null;
    } else if (a.k === "nudge") model.commit(moveSel(doc, sel!, a.dx, a.dy), "nudge");
    else space.current = true;
    e.preventDefault();
    e.stopPropagation();
  };

  return (
    <div style={{ display: "grid", gridTemplateColumns: "minmax(0,1fr) 232px", gridTemplateRows: "auto minmax(0,1fr)", height, margin: "0 0 -8px" }}>
      {/* toolbar */}
      <SymbolToolbar
        tool={tool}
        onTool={(k) => {
          setPoly(null);
          setTool(k);
        }}
        fieldKind={fieldKind}
        setFieldKind={setFieldKind}
        fieldKinds={fieldKinds}
        turn={turn}
        canUndo={model.canUndo}
        canRedo={model.canRedo}
        undo={model.undo}
        redo={model.redo}
        hasSel={!!sel}
        remove={remove}
        fit={fit}
        snap={snap}
        setSnap={setSnap}
        coord={coord}
      />

      {/* surface */}
      <div
        ref={wrap}
        tabIndex={0}
        onKeyDown={onKey}
        onKeyUp={(e) => {
          if (e.key === " ") space.current = false;
        }}
        style={{ position: "relative", minWidth: 0, minHeight: 0, borderTop: "1px solid var(--line)", borderBottom: "1px solid var(--line)", outline: "none", overflow: "hidden" }}
      >
        <canvas ref={cv} style={{ position: "absolute", inset: 0, width: "100%", height: "100%", touchAction: "none" }} onMouseDown={(e) => e.preventDefault()} onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onUp} onContextMenu={(e) => e.preventDefault()} />
        {textAt && (
          <TextEntry
            at={textAt}
            view={view}
            size={size}
            value={textVal}
            onChange={(v) => {
              setTextVal(v);
              if (textRef.current) textRef.current.val = v;
            }}
            onCommit={commitText}
            onCancel={() => {
              textRef.current = null;
              setTextAt(null);
            }}
          />
        )}
        {doc.shapes.length === 0 && doc.pins.length === 0 && doc.fields.length === 0 && !textAt && !poly && (
          <div className="sg-muted" style={{ position: "absolute", left: 0, right: 0, top: 12, textAlign: "center", pointerEvents: "none" }}>Leere Zeichnung: Werkzeug wählen und aufziehen; der Einfügepunkt liegt im Kreuz der Achsen.</div>
        )}
      </div>

      {/* properties */}
      <SymbolProps doc={doc} sel={sel} fieldKinds={fieldKinds} pen={pen} setPenField={setPenField} setNum={setNum} setText={setText} editPin={editPin} editField={editField} setPoly={(closed) => editShape((s) => setClosed(s, closed), "closed")} remove={remove} aside={aside} />
    </div>
  );
}
