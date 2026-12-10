import { allConns, shownAt } from "../devTypeLogic";
import type { SymbolDocModel } from "../SymbolCanvas";
import { nextPin, patchPin } from "../symbolEditLogic";
import type { DevTypeState } from "./useDevType";

/**
 * Beside the drawing surface while a part symbol of the open device type is drawn: its connections. A click gives the
 * selected pin that connection, or draws a new pin for it; the part maps the pin to the connection.
 */
export function DrawConns({ dt, model }: { dt: DevTypeState; model: SymbolDocModel }) {
  const t = dt.t;
  const dp = dt.drawPart;
  if (!t || !dp) return null;
  const pins = model.doc.pins;
  const selPin = model.sel?.t === "pin" ? model.sel.i : null;
  const assign = (conn: string) => {
    const at = selPin ?? pins.length;
    const next = selPin === null ? [...pins, { ...nextPin(pins), name: conn }] : patchPin(pins, selPin, { name: conn });
    model.commit({ ...model.doc, pins: next });
    model.setSel({ t: "pin", i: at });
    dt.followDrawing(next, [...dp.assigned.filter((c) => c !== conn), conn]);
  };
  return (
    <div style={{ display: "grid", gap: 2 }} aria-label="Anschlüsse des Gerätetyps">
      <div className="sg-muted">{selPin === null ? "Anschluss als neuen Pin setzen" : `Pin ${selPin + 1} zuordnen`}</div>
      {allConns(t).map((c) => {
        const at = shownAt(t, c.name);
        const here = at.find(([p]) => p === dp.part);
        const elsewhere = !here && at.length > 0;
        return (
          <button
            key={c.name}
            type="button"
            className="sg-btn"
            style={{ justifyContent: "space-between", display: "flex", color: elsewhere ? "var(--ink-muted)" : undefined }}
            title={c.option ? `Option ${c.option}` : undefined}
            onClick={() => assign(c.name)}
          >
            <span className="mono">{c.name}</span>
            <span className="sg-muted">{here ? `Pin ${here[1] + 1}` : elsewhere ? "anderes Symbol" : ""}</span>
          </button>
        );
      })}
    </div>
  );
}
