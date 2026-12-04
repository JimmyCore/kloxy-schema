// Symbol-Wähler (Designsystem: SymbolPicker). Öffnet am Cursor (Einfg oder Werkzeug „Symbol“), zeigt nur Symbole der Blattart.
// Pfeiltasten wählen, Enter setzt das Werkzeug scharf, danach klickt man ins Blatt. Esc schliesst.

import { MagnifyingGlass } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { execKernel } from "../commands/registry";
import { core, type SymHit } from "../ipc";
import { decodePage, drawItems, type PageData } from "../sheet";
import { store, useUi, view } from "../state";
import { onSymbolsChanged } from "./symbolCache";

const cache = new Map<string, Promise<PageData | null>>();
onSymbolsChanged(() => cache.clear());

/** Zeichenliste eines Symbols (um den Einfügepunkt), einmal je Symbol geholt. */
export function loadSymbol(id: string): Promise<PageData | null> {
  let p = cache.get(id);
  if (!p) {
    p = core.symbol(id).then(decodePage).catch(() => null);
    cache.set(id, p);
  }
  return p;
}

function Thumb({ id }: { id: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let alive = true;
    void loadSymbol(id).then((d) => {
      const cv = ref.current;
      if (!alive || !cv || !d) return;
      const dpr = window.devicePixelRatio || 1;
      const size = 26;
      cv.width = size * dpr;
      cv.height = size * dpr;
      const ctx = cv.getContext("2d")!;
      const look = view.sheet?.look;
      ctx.fillStyle = look?.paper ?? "#fff";
      ctx.fillRect(0, 0, cv.width, cv.height);
      // Rahmen des Symbols einpassen
      let [x0, y0, w, h] = d.paper;
      let [x1, y1] = [x0 + w, y0 + h];
      for (const it of d.items) {
        if (it.k === 0 && it.pts.length) {
          for (let i = 0; i < it.pts.length; i += 2) {
            x0 = Math.min(x0, it.pts[i]);
            x1 = Math.max(x1, it.pts[i]);
            y0 = Math.min(y0, it.pts[i + 1]);
            y1 = Math.max(y1, it.pts[i + 1]);
          }
        }
      }
      w = Math.max(1, x1 - x0);
      h = Math.max(1, y1 - y0);
      const pad = 3;
      const zoom = Math.min((size - 2 * pad) / w, (size - 2 * pad) / h, 3);
      const ox = (size - w * zoom) / 2 - x0 * zoom;
      const oy = (size - h * zoom) / 2;
      // nur Linien und Texte; Texte im Symbol sind zu klein für die Vorschau
      const items = d.items.filter((i) => i.k === 0);
      drawItems(ctx, items, { zoom, ox, oy, paperH: y1, dpr }, { map: look?.map });
    });
    return () => {
      alive = false;
    };
  }, [id]);
  return <canvas ref={ref} className="sym" style={{ width: 28, height: 28, border: "1px solid var(--line)", background: "var(--paper)" }} />;
}

export function SymbolPicker() {
  const open = useUi((s) => s.picker);
  const page = useUi((s) => s.page);
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<SymHit[]>([]);
  const [sel, setSel] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const seq = useRef(0);

  useEffect(() => {
    if (open) {
      setQ("");
      setSel(0);
      setTimeout(() => input.current?.focus(), 0);
    }
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const n = ++seq.current;
    const t = setTimeout(() => {
      void core.symbols(q, page).then((r) => {
        if (n === seq.current) {
          setHits(r);
          setSel(0);
        }
      });
    }, q ? 90 : 0);
    return () => clearTimeout(t);
  }, [open, q, page]);

  if (!open) return null;
  const close = () => store.set({ picker: false });
  const pick = async (h: SymHit) => {
    close();
    await execKernel("tool.place", h.id);
    void loadSymbol(h.id).then((d) => view.sheet?.seedGhost(h.id, d?.items ?? null));
  };
  // Ziehen: ein Symbol aus der Liste aufs Blatt ziehen. Ab 8 Pixel Bewegung schliesst der Wähler, das Werkzeug ist scharf und das
  // Schattenbild folgt dem Zeiger (wie nach der Wahl); Loslassen über dem Blatt setzt das Symbol, daneben bleibt das Werkzeug scharf.
  const startDrag = (e: React.PointerEvent, h: SymHit) => {
    if (e.button !== 0) return;
    const [x0, y0] = [e.clientX, e.clientY];
    let armed: Promise<void> | null = null;
    const onMove = (m: PointerEvent) => {
      if (!armed && Math.hypot(m.clientX - x0, m.clientY - y0) > 8) armed = pick(h);
    };
    const end = (u: PointerEvent) => {
      window.removeEventListener("pointermove", onMove, true);
      window.removeEventListener("pointerup", end, true);
      window.removeEventListener("pointercancel", end, true);
      if (armed && u.type === "pointerup") {
        const c = view.sheet;
        // das Werkzeug wird gerade scharf gestellt: erst danach klicken. Esc oder Rechtsklick während des Ziehens haben es beendet:
        // dann wird nichts gesetzt (und kein Klick im Auswahl-Werkzeug daraus)
        void armed.then(() => {
          if (store.get().tool === "place") c?.clickAtClient(u.clientX, u.clientY, u.altKey);
        });
      }
    };
    window.addEventListener("pointermove", onMove, true);
    window.addEventListener("pointerup", end, true);
    window.addEventListener("pointercancel", end, true);
  };
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      close();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setSel(Math.min(hits.length - 1, sel + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSel(Math.max(0, sel - 1));
    } else if (e.key === "Enter" && hits[sel]) {
      e.preventDefault();
      void pick(hits[sel]);
    }
  };
  // Position: am letzten Zeigerort über dem Blatt, im Fenster gehalten
  const at = view.sheet?.lastClient ?? { x: 600, y: 300 };
  const left = Math.max(8, Math.min(at.x + 12, window.innerWidth - 340));
  const top = Math.max(8, Math.min(at.y + 12, window.innerHeight - 420));
  return (
    <div style={{ position: "fixed", inset: 0, zIndex: 40 }} onMouseDown={close}>
      <div className="sg-pop sg-picker" role="dialog" aria-label="Symbol wählen" style={{ position: "absolute", left, top, width: 320 }} onMouseDown={(e) => e.stopPropagation()} onKeyDown={onKey}>
        <div className="search">
          <div className="sg-input is-focus">
            <MagnifyingGlass size={16} aria-hidden="true" />
            <input ref={input} value={q} onChange={(e) => setQ(e.target.value)} placeholder="Symbol suchen: Motor, Schütz, Klemme …" aria-label="Symbol suchen" style={{ flex: 1, minWidth: 0, background: "transparent", border: 0, outline: 0, color: "var(--ink)", font: "inherit" }} />
          </div>
        </div>
        <div style={{ maxHeight: 336, overflowY: "auto" }}>
          {hits.length === 0 && <div className="sg-muted" style={{ padding: "8px 12px" }}>{q ? "Kein Symbol gefunden." : "Keine Symbolbibliothek gefunden. Einstellungen › Ordner kommt mit T8."}</div>}
          {hits.map((h, i) => (
            <div key={h.id} role="option" aria-selected={i === sel} ref={(el) => {
                if (i === sel) el?.scrollIntoView({ block: "nearest" });
              }} className={`sg-row${i === sel ? " is-selected is-focus" : ""}`} onMouseMove={() => setSel(i)} onPointerDown={(e) => startDrag(e, h)} onClick={() => void pick(h)} title={`${h.id}, ${h.group}, aufs Blatt ziehen setzt es dort`}>
              <Thumb id={h.id} />
              <span className="label">{h.name}</span>
              <span className="end sg-mono">{h.label || h.id}</span>
            </div>
          ))}
        </div>
        <div className="foot">
          <span className="sg-key">Enter</span>wählen <span className="sg-key">Esc</span>schliessen
          <span style={{ marginLeft: "auto" }}>{hits[0] ? (hits[0].principle ? "Prinzip" : "Elektro") : ""}</span>
        </div>
      </div>
    </div>
  );
}
