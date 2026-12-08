// Zeichenfläche des Symbol-Editors (Fenster „Symbol-Editor“, Reiter „Zeichnen“). Zeigt die Zeichnung eines Symbols
// (Linien, Rechtecke, Ovale, Kreise, Bögen, Vielecke, Texte; Kurven als Linienzug), die Anschlusspunkte und die
// Textfelder. Wählen, Verschieben, Aufziehen, Felder und Anschlusspunkte setzen, Spiegeln, Drehen, Löschen, Rückgängig
// gelten nur im Editor; gespeichert wird über `sym.edit` / `sym.save` (`draw`, `field_boxes`). Koordinaten wie im
// Symbol: pt, Ursprung = Einfügepunkt, y nach oben.

import { ArrowClockwise, ArrowUUpLeft, ArrowUUpRight, ArrowsOutSimple, Circle, CircleHalf, Cursor, DotOutline, Egg, FlipHorizontal, LineSegment, Polygon, Rectangle, TextT, Textbox, Trash } from "@phosphor-icons/react";
import { useEffect, useRef, useState, type ComponentType, type ReactNode, type KeyboardEvent as RKeyEvent, type PointerEvent as RPointerEvent } from "react";
import type { DrawField, DrawShape, Pin } from "../../ipc_catalog";
import type { Doc, Sel, SymbolDocModel } from "./symbol/doc";
import { boundsOf, drawField, drawGrid, drawHandles, drawPin, drawShape, readColors, sx, sy, type View } from "./symbol/draw";
import { anchorOf, baseShape, centerOf, dragHandle, fmt, GRID, Handle, handlesOf, hitField, hitShape, moveShape, snapV, textBox, turnField, turnPin, turnShape, type P, type Turn } from "./symbol/geom";
import { SymbolProps } from "./symbol/Props";

export { useSymbolDoc } from "./symbol/doc";
export type { SymbolDocModel } from "./symbol/doc";

export type Tool = "select" | "line" | "rect" | "oval" | "circle" | "arc" | "poly" | "text" | "field" | "pin";
type Span = "line" | "rect" | "oval" | "circle" | "arc";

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

type Drag =
  | { k: "pan"; x: number; y: number; ox: number; oy: number }
  | { k: "move"; start: Doc; sel: NonNullable<Sel>; p0: P; anchor: P; moved: boolean }
  | { k: "handle"; start: Doc; i: number; h: number; moved: boolean }
  | { k: "create"; tool: Span; a: P; b: P };

/** Form, die das Aufziehen von `a` nach `b` ergibt (Kreis und Bogen: `a` ist der Mittelpunkt). */
function spanShape(tool: Span, a: P, b: P): DrawShape | null {
  const w = Math.abs(a[0] - b[0]);
  const h = Math.abs(a[1] - b[1]);
  if (tool === "line") return w + h < 0.5 ? null : baseShape("line", [a[0], a[1], b[0], b[1]]);
  if (tool === "circle" || tool === "arc") {
    const r = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (r < 0.5) return null;
    const box = [a[0] - r, a[1] - r, 2 * r, 2 * r];
    // Bogen: obere Hälfte, von links über oben nach rechts
    return tool === "arc" ? baseShape("arc", [...box, 270, 180]) : baseShape("oval", box);
  }
  return w < 0.5 || h < 0.5 ? null : baseShape(tool, [Math.min(a[0], b[0]), Math.min(a[1], b[1]), w, h]);
}

// ---------------------------------------------------------------- Zeichenfläche

/** Zeichenfläche mit Werkzeugleiste und Eigenschaften der Auswahl. Füllt die Höhe des Fensterinhalts. */
export function SymbolCanvas({ model, height, fieldKinds, aside }: { model: SymbolDocModel; height: string; fieldKinds: [string, string][]; aside?: ReactNode }) {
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
  // Vieleck im Entstehen: gesetzte Punkte und der Zeiger
  const [poly, setPoly] = useState<{ pts: P[]; at: P } | null>(null);
  const [fieldKind, setFieldKind] = useState("sKen");
  const [textAt, setTextAt] = useState<P | null>(null);
  const [textVal, setTextVal] = useState("");
  // Stand der Texteingabe für die Handler (Eingabefeld und Zeiger lösen sich gegenseitig aus)
  const textRef = useRef<{ at: P; val: string } | null>(null);
  const drag = useRef<Drag | null>(null);
  const space = useRef(false);
  const fields = doc.fields;
  const ports = src?.ports ?? [];

  // Grösse der Zeichenfläche
  useEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize([el.clientWidth, el.clientHeight]));
    ro.observe(el);
    setSize([el.clientWidth, el.clientHeight]);
    return () => ro.disconnect();
  }, []);

  const fit = () => {
    const [w, h] = size;
    if (w < 40 || h < 40) return;
    const b = boundsOf(doc, src?.frame ?? null, doc.fields);
    const zoom = Math.max(0.5, Math.min(14, Math.min((w - 60) / (b[2] - b[0]), (h - 60) / (b[3] - b[1]))));
    setView({ zoom, ox: w / 2 - ((b[0] + b[2]) / 2) * zoom, oy: h / 2 + ((b[1] + b[3]) / 2) * zoom });
  };
  // nach dem Laden eines Symbols einpassen
  useEffect(() => {
    fit();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [model.fitKey, size[0] > 0 && size[1] > 0]);

  // Bild
  useEffect(() => {
    const c = cv.current;
    if (!c || size[0] < 10) return;
    const dpr = window.devicePixelRatio || 1;
    c.width = Math.round(size[0] * dpr);
    c.height = Math.round(size[1] * dpr);
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const col = readColors();
    ctx.fillStyle = col.paper;
    ctx.fillRect(0, 0, size[0], size[1]);
    drawGrid(ctx, view, size[0], size[1], col);
    fields.forEach((f, i) => drawField(ctx, view, f, col, sel?.t === "field" && sel.i === i));
    ctx.textAlign = "left";
    ctx.fillStyle = col.muted;
    ctx.strokeStyle = col.muted;
    ctx.lineWidth = 1;
    for (const p of ports) {
      const x = sx(view, p[0]);
      const y = sy(view, p[1]);
      ctx.beginPath();
      ctx.moveTo(x, y - 4);
      ctx.lineTo(x + 4, y);
      ctx.lineTo(x, y + 4);
      ctx.lineTo(x - 4, y);
      ctx.closePath();
      ctx.stroke();
    }
    doc.shapes.forEach((s, i) => drawShape(ctx, view, s, sel?.t === "shape" && sel.i === i ? col.select : col.ink));
    doc.pins.forEach((p, i) => drawPin(ctx, view, p, sel?.t === "pin" && sel.i === i ? col.select : col.accent, sel?.t === "pin" && sel.i === i));
    if (sel?.t === "shape" && doc.shapes[sel.i]) drawHandles(ctx, view, doc.shapes[sel.i], col);
    if (preview) {
      const s = spanShape(preview.tool, preview.a, preview.b);
      if (s) drawShape(ctx, view, { ...s, width: pen.width, dashed: pen.dashed, filled: pen.filled && s.kind !== "line" && s.kind !== "arc" }, col.select);
    }
    if (poly) {
      const s = { ...baseShape("poly", []), pts: [...poly.pts, poly.at], width: pen.width, dashed: pen.dashed };
      drawShape(ctx, view, s, col.select);
      // erster Punkt: hier schliesst ein Klick das Vieleck
      if (poly.pts.length >= 3) drawHandles(ctx, view, { ...baseShape("poly", []), pts: [poly.pts[0]] }, col);
    }
  }, [doc, sel, view, size, preview, poly, pen, fields, ports]);

  // ------------------------------------------------------------ Zeiger
  const world = (e: { clientX: number; clientY: number }): P => {
    const r = cv.current!.getBoundingClientRect();
    return [(e.clientX - r.left - view.ox) / view.zoom, (view.oy - (e.clientY - r.top)) / view.zoom];
  };
  const tol = Math.max(0.6, 6 / view.zoom);
  const snapP = (p: P): P => [snapV(p[0], snap), snapV(p[1], snap)];
  const hitPin = (p: P) => {
    let best = -1;
    let bd = 8 / view.zoom;
    doc.pins.forEach((q, i) => {
      const d = Math.hypot(q.x - p[0], q.y - p[1]);
      if (d <= bd) {
        bd = d;
        best = i;
      }
    });
    return best;
  };
  const hitAny = (p: P): Sel => {
    const i = hitPin(p);
    if (i >= 0) return { t: "pin", i };
    for (let k = doc.shapes.length - 1; k >= 0; k--) if (hitShape(doc.shapes[k], p, tol)) return { t: "shape", i: k };
    for (let k = doc.fields.length - 1; k >= 0; k--) if (hitField(doc.fields[k], p, 0)) return { t: "field", i: k };
    return null;
  };
  /** Bezugspunkt der Auswahl, der beim Verschieben aufs Raster fällt */
  const anchorSel = (s: NonNullable<Sel>): P => (s.t === "pin" ? [doc.pins[s.i].x, doc.pins[s.i].y] : s.t === "field" ? [doc.fields[s.i].rect[0], doc.fields[s.i].rect[1]] : anchorOf(doc.shapes[s.i]));
  /** Auswahl um (dx, dy) verschoben */
  const moved = (d: Doc, s: NonNullable<Sel>, dx: number, dy: number): Doc =>
    s.t === "pin"
      ? { ...d, pins: d.pins.map((q, i) => (i === s.i ? { ...q, x: q.x + dx, y: q.y + dy } : q)) }
      : s.t === "field"
        ? { ...d, fields: d.fields.map((q, i) => (i === s.i ? { ...q, rect: [q.rect[0] + dx, q.rect[1] + dy, q.rect[2], q.rect[3]] as DrawField["rect"] } : q)) }
        : { ...d, shapes: d.shapes.map((q, i) => (i === s.i ? moveShape(q, dx, dy) : q)) };
  const hitHandle = (p: P): number => {
    if (sel?.t !== "shape" || !doc.shapes[sel.i]) return -1;
    return handlesOf(doc.shapes[sel.i]).findIndex((h) => Math.abs(h[0] - p[0]) * view.zoom <= Handle && Math.abs(h[1] - p[1]) * view.zoom <= Handle);
  };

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
      const h = hitHandle(p);
      if (h >= 0) {
        drag.current = { k: "handle", start: doc, i: sel!.i, h, moved: false };
        return;
      }
      const hit = hitAny(p);
      if (hit) {
        setSel(hit);
        drag.current = { k: "move", start: doc, sel: hit, p0: p, anchor: anchorSel(hit), moved: false };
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
      // Klick auf den ersten Punkt schliesst, Doppelklick (gleicher Punkt) beendet offen
      if (pts.length >= 3 && Math.hypot(q[0] - pts[0][0], q[1] - pts[0][1]) * view.zoom <= Handle + 2) finishPoly(true);
      else if (pts.length >= 2 && (e.detail >= 2 || (q[0] === pts[pts.length - 1][0] && q[1] === pts[pts.length - 1][1]))) finishPoly(false);
      else setPoly({ pts: [...pts, q], at: q });
    } else if (tool === "field") {
      const q = snapP(p);
      // Grösse wie die übrigen Felder des Symbols, sonst 10 pt; der Klick ist die obere linke Ecke
      const size = doc.fields[0]?.size ?? 10;
      const h = Math.ceil(size);
      const f: DrawField = { kind: fieldKind, rect: [q[0], q[1] - h, 40, h], size, just: 0, sample: "", src: null };
      model.commit({ ...doc, fields: [...doc.fields, f] });
      setSel({ t: "field", i: doc.fields.length });
      setTool("select");
    } else if (tool === "text") {
      const at = snapP(p);
      textRef.current = { at, val: "" };
      setTextAt(at);
      setTextVal("");
    } else if (tool === "pin") {
      const q = snapP(p);
      // nächster freier Name (nach dem Löschen eines mittleren Anschlusses gibt es sonst doppelte)
      const used = new Set(doc.pins.map((p) => p.name.trim()));
      let nr = doc.pins.length + 1;
      for (let k = 1; k <= doc.pins.length + 1; k++) if (!used.has(String(k))) { nr = k; break; }
      const name = String(nr);
      model.commit({ ...doc, pins: [...doc.pins, { name, x: q[0], y: q[1], src: null }] });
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
      cv.current!.style.cursor = tool !== "select" ? "crosshair" : hitHandle(p) >= 0 ? "nwse-resize" : hitAny(p) ? "move" : "default";
      return;
    }
    if (d.k === "pan") {
      setView({ ...view, ox: d.ox + e.clientX - d.x, oy: d.oy + e.clientY - d.y });
    } else if (d.k === "move") {
      let dx = p[0] - d.p0[0];
      let dy = p[1] - d.p0[1];
      dx = snapV(d.anchor[0] + dx, snap) - d.anchor[0];
      dy = snapV(d.anchor[1] + dy, snap) - d.anchor[1];
      if (dx === 0 && dy === 0 && !d.moved) return;
      d.moved = true;
      model.live(moved(d.start, d.sel, dx, dy));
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
      const s = spanShape(d.tool, d.a, d.b);
      if (!s) return;
      s.width = pen.width;
      s.dashed = pen.dashed;
      s.filled = pen.filled && s.kind !== "line" && s.kind !== "arc";
      model.commit({ ...doc, shapes: [...doc.shapes, s] });
      setSel({ t: "shape", i: doc.shapes.length });
      setTool("select");
    }
  };

  /** Vieleck übernehmen (`closed`: geschlossen, sonst offener Linienzug) */
  const finishPoly = (closed: boolean) => {
    const pts = poly?.pts ?? [];
    setPoly(null);
    if (pts.length < 2) return;
    const s: DrawShape = { ...baseShape("poly", []), pts, closed: closed && pts.length > 2, width: pen.width, dashed: pen.dashed, filled: pen.filled && closed && pts.length > 2 };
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
    const size = 12;
    const [w, h] = textBox(t, size);
    const s = { ...baseShape("text", [at[0], at[1] - h, w, h]), text: t, size };
    model.commit({ ...doc, shapes: [...doc.shapes, s] });
    setSel({ t: "shape", i: doc.shapes.length });
    setTool("select");
  };

  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    const r = cv.current!.getBoundingClientRect();
    const mx = e.clientX - r.left;
    const my = e.clientY - r.top;
    const k = Math.exp(-e.deltaY * 0.0015);
    const zoom = Math.max(0.4, Math.min(30, view.zoom * k));
    const f = zoom / view.zoom;
    setView({ zoom, ox: mx - (mx - view.ox) * f, oy: my - (my - view.oy) * f });
  };
  // `wheel` muss nicht-passiv sein, damit die Seite nicht mitscrollt
  useEffect(() => {
    const c = cv.current;
    if (!c) return;
    c.addEventListener("wheel", onWheel, { passive: false });
    return () => c.removeEventListener("wheel", onWheel);
  });

  // ------------------------------------------------------------ Bearbeiten
  const remove = () => {
    if (!sel) return;
    model.commit(sel.t === "pin" ? { ...doc, pins: doc.pins.filter((_, i) => i !== sel.i) } : sel.t === "field" ? { ...doc, fields: doc.fields.filter((_, i) => i !== sel.i) } : { ...doc, shapes: doc.shapes.filter((_, i) => i !== sel.i) });
    setSel(null);
  };
  /** Spiegeln oder Drehen: eine gewählte Form um ihre Mitte, sonst die ganze Zeichnung (mit Anschlüssen und Feldern) um den Einfügepunkt */
  const turn = (t: Turn) => {
    if (sel?.t === "shape" && doc.shapes[sel.i]) {
      const c = centerOf(doc.shapes[sel.i]);
      model.commit({ ...doc, shapes: doc.shapes.map((s, i) => (i === sel.i ? turnShape(s, c, t) : s)) });
      return;
    }
    const c: P = [0, 0];
    model.commit({ shapes: doc.shapes.map((s) => turnShape(s, c, t)), pins: doc.pins.map((p) => turnPin(p, c, t)), fields: doc.fields.map((f) => turnField(f, c, t)) });
  };
  const editField = (patch: Partial<DrawField>, key: string) => {
    if (sel?.t !== "field") return;
    model.commit({ ...doc, fields: doc.fields.map((f, i) => (i === sel.i ? { ...f, ...patch } : f)) }, key);
  };
  const editShape = (fn: (s: DrawShape) => DrawShape, key: string) => {
    if (sel?.t !== "shape") return;
    model.commit({ ...doc, shapes: doc.shapes.map((s, i) => (i === sel.i ? fn(s) : s)) }, key);
  };
  const editPin = (patch: Partial<Pin>, key: string) => {
    if (sel?.t !== "pin") return;
    model.commit({ ...doc, pins: doc.pins.map((p, i) => (i === sel.i ? { ...p, ...patch } : p)) }, key);
  };
  const setNum = (idx: number, v: number, key: string) => editShape((s) => ({ ...s, nums: s.nums.map((n, k) => (k === idx ? v : n)) }), `${key}${idx}`);
  const setPenField = (patch: Partial<typeof pen>) => {
    setPen({ ...pen, ...patch });
    if (sel?.t === "shape") editShape((s) => ({ ...s, width: patch.width ?? s.width, dashed: patch.dashed ?? s.dashed, filled: s.kind === "rect" || s.kind === "oval" || (s.kind === "poly" && s.closed) ? patch.filled ?? s.filled : s.filled }), `pen${Object.keys(patch)[0]}`);
  };
  const setText = (text: string, size: number) =>
    editShape((s) => {
      const [w, h] = textBox(text || " ", size);
      return { ...s, text, size, nums: [s.nums[0], s.nums[1], w, h] };
    }, "text");

  const onKey = (e: RKeyEvent) => {
    const t = e.target as HTMLElement;
    if (t.closest("input, textarea, select")) return;
    const ctrl = e.ctrlKey || e.metaKey;
    if (ctrl && e.key.toLowerCase() === "z" && !e.shiftKey) model.undo();
    else if (ctrl && (e.key.toLowerCase() === "y" || (e.key.toLowerCase() === "z" && e.shiftKey))) model.redo();
    else if (e.key === "Enter" && poly) finishPoly(false);
    else if (e.key === "Delete" || e.key === "Backspace") remove();
    else if (e.key === "Escape") {
      if (tool !== "select" || sel || textAt || poly) {
        setPoly(null);
        setTool("select");
        setSel(null);
        textRef.current = null;
        setTextAt(null);
        setPreview(null);
        drag.current = null;
      } else return; // sonst schliesst Esc das Fenster
    } else if (e.key.startsWith("Arrow") && sel && !ctrl) {
      const st = e.shiftKey ? GRID * 4 : GRID;
      const dx = e.key === "ArrowLeft" ? -st : e.key === "ArrowRight" ? st : 0;
      const dy = e.key === "ArrowUp" ? st : e.key === "ArrowDown" ? -st : 0;
      model.commit(moved(doc, sel, dx, dy), "nudge");
    } else if (e.key === " ") {
      space.current = true;
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };


  return (
    <div style={{ display: "grid", gridTemplateColumns: "minmax(0,1fr) 232px", gridTemplateRows: "auto minmax(0,1fr)", height, margin: "0 0 -8px" }}>
      {/* Werkzeugleiste */}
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
              onClick={() => {
                setPoly(null);
                setTool(k);
              }}
            >
              <I size={16} />
            </button>
          ))}
        </div>
        {tool === "field" && (
          <select className="sg-input" style={{ width: 130, flex: "none" }} value={fieldKind} aria-label="Art des Textfelds" onChange={(e) => setFieldKind(e.target.value)}>
            {fieldKinds.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
          </select>
        )}
        <button type="button" className="sg-btn sg-btn--icon" title="Spiegeln: die gewählte Form, sonst alles am Einfügepunkt" aria-label="Spiegeln" onClick={() => turn("mirror")}><FlipHorizontal size={16} /></button>
        <button type="button" className="sg-btn sg-btn--icon" title="Um 90° drehen: die gewählte Form, sonst alles um den Einfügepunkt" aria-label="Drehen" onClick={() => turn("rotate")}><ArrowClockwise size={16} /></button>
        <button type="button" className="sg-btn sg-btn--icon" title="Rückgängig (Strg+Z)" aria-label="Rückgängig" disabled={!model.canUndo} onClick={model.undo}><ArrowUUpLeft size={16} /></button>
        <button type="button" className="sg-btn sg-btn--icon" title="Wiederholen (Strg+Y)" aria-label="Wiederholen" disabled={!model.canRedo} onClick={model.redo}><ArrowUUpRight size={16} /></button>
        <button type="button" className="sg-btn sg-btn--icon" title="Auswahl löschen (Entf)" aria-label="Auswahl löschen" disabled={!sel} onClick={remove}><Trash size={16} /></button>
        <button type="button" className="sg-btn sg-btn--icon" title="Zeichnung einpassen" aria-label="Zeichnung einpassen" onClick={fit}><ArrowsOutSimple size={16} /></button>
        <label className="sg-cb" title="Punkte rasten auf dem 2,5-pt-Raster ein"><input type="checkbox" checked={snap} onChange={(e) => setSnap(e.target.checked)} />Raster</label>
        <span ref={coord} className="sg-muted sg-mono" style={{ marginLeft: "auto", minWidth: 84, textAlign: "right" }} aria-label="Zeigerlage" />
      </div>

      {/* Fläche */}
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
          <input
            className="sg-input"
            autoFocus
            value={textVal}
            placeholder="Text, dann Enter"
            aria-label="Neuer Text"
            style={{ position: "absolute", left: Math.max(4, Math.min(size[0] - 180, sx(view, textAt[0]))), top: Math.max(4, Math.min(size[1] - 30, sy(view, textAt[1]) - 12)), width: 170 }}
            onChange={(e) => {
              setTextVal(e.target.value);
              if (textRef.current) textRef.current.val = e.target.value;
            }}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === "Enter") commitText();
              if (e.key === "Escape") {
                textRef.current = null;
                setTextAt(null);
              }
            }}
            onBlur={commitText}
          />
        )}
        {doc.shapes.length === 0 && doc.pins.length === 0 && doc.fields.length === 0 && !textAt && !poly && (
          <div className="sg-muted" style={{ position: "absolute", left: 0, right: 0, top: 12, textAlign: "center", pointerEvents: "none" }}>Leere Zeichnung: Werkzeug wählen und aufziehen; der Einfügepunkt liegt im Kreuz der Achsen.</div>
        )}
      </div>

      {/* Eigenschaften */}
      <SymbolProps doc={doc} sel={sel} fieldKinds={fieldKinds} pen={pen} setPenField={setPenField} setNum={setNum} setText={setText} editPin={editPin} editField={editField} setPoly={(closed) => editShape((s) => ({ ...s, closed, filled: closed && s.filled }), "closed")} remove={remove} aside={aside} />
    </div>
  );
}
