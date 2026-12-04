// Zeichenfläche des Symbol-Editors (Fenster „Symbol-Editor“, Reiter „Zeichnen“). Zeigt die Zeichnung eines Symbols
// (Linien, Rechtecke, Ovale, Texte; Bögen, Vielecke und Kurven als Linienzug), die Anschlusspunkte und die Textfelder.
// Wählen, Verschieben, Aufziehen, Anschlusspunkte setzen, Löschen, Rückgängig gelten nur im Editor; gespeichert wird
// über `sym.edit` / `sym.save` (`draw`). Koordinaten wie im Symbol: pt, Ursprung = Einfügepunkt, y nach oben.

import { ArrowUUpLeft, ArrowUUpRight, ArrowsOutSimple, Trash } from "@phosphor-icons/react";
import { useEffect, useRef, useState, type KeyboardEvent as RKeyEvent, type PointerEvent as RPointerEvent } from "react";
import type { DrawShape, Pin } from "../../ipc_catalog";
import type { Doc, Sel, SymbolDocModel } from "./symbol/doc";
import { boundsOf, drawField, drawGrid, drawHandles, drawPin, drawShape, readColors, sx, sy, type View } from "./symbol/draw";
import { anchorOf, baseShape, dragHandle, fmt, GRID, Handle, handlesOf, hitShape, moveShape, snapV, textBox, type P } from "./symbol/geom";
import { SymbolProps } from "./symbol/Props";

export { useSymbolDoc } from "./symbol/doc";
export type { SymbolDocModel } from "./symbol/doc";

export type Tool = "select" | "line" | "rect" | "oval" | "text" | "pin";

const TOOLS: [Tool, string, string][] = [
  ["select", "Wählen", "Wählen und verschieben (Esc)"],
  ["line", "Linie", "Linie aufziehen"],
  ["rect", "Rechteck", "Rechteck aufziehen"],
  ["oval", "Oval", "Oval aufziehen"],
  ["text", "Text", "Text setzen: klicken, tippen, Enter"],
  ["pin", "Anschluss", "Anschlusspunkt setzen: klicken"],
];

type Drag =
  | { k: "pan"; x: number; y: number; ox: number; oy: number }
  | { k: "move"; start: Doc; sel: NonNullable<Sel>; p0: P; anchor: P; moved: boolean }
  | { k: "handle"; start: Doc; i: number; h: number; moved: boolean }
  | { k: "create"; tool: "line" | "rect" | "oval"; a: P; b: P };

// ---------------------------------------------------------------- Zeichenfläche

/** Zeichenfläche mit Werkzeugleiste und Eigenschaften der Auswahl. Füllt die Höhe des Fensterinhalts. */
export function SymbolCanvas({ model, height }: { model: SymbolDocModel; height: string }) {
  const { doc, sel, setSel, src } = model;
  const wrap = useRef<HTMLDivElement>(null);
  const cv = useRef<HTMLCanvasElement>(null);
  const coord = useRef<HTMLSpanElement>(null);
  const [size, setSize] = useState<[number, number]>([0, 0]);
  const [view, setView] = useState<View>({ zoom: 4, ox: 200, oy: 150 });
  const [tool, setTool] = useState<Tool>("select");
  const [snap, setSnap] = useState(true);
  const [pen, setPen] = useState({ width: 1, dashed: false, filled: false });
  const [preview, setPreview] = useState<{ tool: "line" | "rect" | "oval"; a: P; b: P } | null>(null);
  const [textAt, setTextAt] = useState<P | null>(null);
  const [textVal, setTextVal] = useState("");
  // Stand der Texteingabe für die Handler (Eingabefeld und Zeiger lösen sich gegenseitig aus)
  const textRef = useRef<{ at: P; val: string } | null>(null);
  const drag = useRef<Drag | null>(null);
  const space = useRef(false);
  const fields = src?.fields ?? [];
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
    const b = boundsOf(doc, src?.frame ?? null, fields);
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
    for (const f of fields) drawField(ctx, view, f, col);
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
      const a = preview.a;
      const b = preview.b;
      const s = preview.tool === "line" ? baseShape("line", [a[0], a[1], b[0], b[1]]) : baseShape(preview.tool, [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1])]);
      drawShape(ctx, view, { ...s, width: pen.width, dashed: pen.dashed, filled: pen.filled && preview.tool !== "line" }, col.select);
    }
  }, [doc, sel, view, size, preview, pen, fields, ports]);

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
    return null;
  };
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
        const anchor: P = hit.t === "pin" ? [doc.pins[hit.i].x, doc.pins[hit.i].y] : anchorOf(doc.shapes[hit.i]);
        drag.current = { k: "move", start: doc, sel: hit, p0: p, anchor, moved: false };
      } else {
        setSel(null);
        drag.current = { k: "pan", x: e.clientX, y: e.clientY, ox: view.ox, oy: view.oy };
      }
    } else if (tool === "line" || tool === "rect" || tool === "oval") {
      const a = snapP(p);
      drag.current = { k: "create", tool, a, b: a };
      setPreview({ tool, a, b: a });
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
      const s = d.sel;
      model.live(s.t === "pin" ? { ...d.start, pins: d.start.pins.map((q, i) => (i === s.i ? { ...q, x: q.x + dx, y: q.y + dy } : q)) } : { ...d.start, shapes: d.start.shapes.map((q, i) => (i === s.i ? moveShape(q, dx, dy) : q)) });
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
      const [a, b] = [d.a, d.b];
      const w = Math.abs(a[0] - b[0]);
      const h = Math.abs(a[1] - b[1]);
      if (d.tool === "line" ? w + h < 0.5 : w < 0.5 || h < 0.5) return;
      const s = d.tool === "line" ? baseShape("line", [a[0], a[1], b[0], b[1]]) : baseShape(d.tool, [Math.min(a[0], b[0]), Math.min(a[1], b[1]), w, h]);
      s.width = pen.width;
      s.dashed = pen.dashed;
      s.filled = pen.filled && d.tool !== "line";
      model.commit({ ...doc, shapes: [...doc.shapes, s] });
      setSel({ t: "shape", i: doc.shapes.length });
      setTool("select");
    }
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
    model.commit(sel.t === "pin" ? { ...doc, pins: doc.pins.filter((_, i) => i !== sel.i) } : { ...doc, shapes: doc.shapes.filter((_, i) => i !== sel.i) });
    setSel(null);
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
    if (sel?.t === "shape") editShape((s) => ({ ...s, width: patch.width ?? s.width, dashed: patch.dashed ?? s.dashed, filled: s.kind === "rect" || s.kind === "oval" ? patch.filled ?? s.filled : s.filled }), `pen${Object.keys(patch)[0]}`);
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
    else if (e.key === "Delete" || e.key === "Backspace") remove();
    else if (e.key === "Escape") {
      if (tool !== "select" || sel || textAt) {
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
      model.commit(sel.t === "pin" ? { ...doc, pins: doc.pins.map((p, i) => (i === sel.i ? { ...p, x: p.x + dx, y: p.y + dy } : p)) } : { ...doc, shapes: doc.shapes.map((s, i) => (i === sel.i ? moveShape(s, dx, dy) : s)) }, "nudge");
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
          {TOOLS.map(([k, l, t]) => (
            <button key={k} type="button" role="tab" aria-selected={tool === k} title={t} className={`sg-btn ${tool === k ? "sg-btn--primary" : "sg-btn--secondary"}`} onClick={() => setTool(k)}>{l}</button>
          ))}
        </div>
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
        {doc.shapes.length === 0 && doc.pins.length === 0 && !textAt && (
          <div className="sg-muted" style={{ position: "absolute", left: 0, right: 0, top: 12, textAlign: "center", pointerEvents: "none" }}>Leere Zeichnung: Werkzeug wählen und aufziehen; der Einfügepunkt liegt im Kreuz der Achsen.</div>
        )}
      </div>

      {/* Eigenschaften */}
      <SymbolProps doc={doc} sel={sel} fieldCount={fields.length} pen={pen} setPenField={setPenField} setNum={setNum} setText={setText} editPin={editPin} remove={remove} />
    </div>
  );
}
