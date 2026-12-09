import { useMemo, useState } from "react";
import { assignRows, assignedCount, cardKey, configArg, fieldArg, filterAssign, firstOfCards, type AssignRow } from "../plcLogic";
import { run } from "../store";
import { Cell } from "./AssignCell";
import { Drawn } from "./Drawn";
import { placeSymbol } from "./plcActions";
import { Note } from "./PlcNote";
import { useOverview } from "./useOverview";

/** Bottom: all channels of all cards as a table. Data point, device, function text, signal and jumper can be changed
 *  directly; the drawn channel boxes follow at once. An empty data point frees the channel. */
export function PlcAssignTable() {
  const ov = useOverview();
  const [q, setQ] = useState("");
  const [card, setCard] = useState("");
  const [onlyUsed, setOnlyUsed] = useState(false);
  const all = useMemo<AssignRow[]>(() => assignRows(ov?.stations ?? []), [ov]);
  const rows = useMemo(() => filterAssign(all, q, card, onlyUsed), [all, q, card, onlyUsed]);
  if (!ov) return <Note />;
  if (all.length === 0)
    return (
      <div className="sps-empty">
        <p>Keine Karte</p>
      </div>
    );
  const set = (r: AssignRow, feld: string, wert: string) => void run("plc.assign", fieldArg(r.st.id, r.slot, r.c.name, feld, wert));
  const cards = firstOfCards(all);
  return (
    <>
      <div className="plc-bar">
        <input className="sg-input" style={{ width: 200 }} placeholder="Filter" aria-label="Belegung filtern" value={q} onChange={(e) => setQ(e.target.value)} />
        <select className="plc-select" aria-label="Karte" value={card} onChange={(e) => setCard(e.target.value)}>
          <option value="">alle Karten</option>
          {cards.map((r) => (
            <option key={cardKey(r)} value={cardKey(r)}>
              {r.m.tag} {r.m.info.typ}
            </option>
          ))}
        </select>
        <label className="sg-cb sg-muted">
          <input type="checkbox" checked={onlyUsed} onChange={(e) => setOnlyUsed(e.target.checked)} /> nur belegte
        </label>
        <span className="grow sg-muted">
          {assignedCount(all)}/{all.length}
        </span>
      </div>
      <table className="sg-table sps-table">
        <thead>
          <tr>
            <th style={{ width: 70 }}>Karte</th>
            <th style={{ width: 44 }}>Kanal</th>
            <th style={{ width: 54 }}>Klemme</th>
            <th style={{ width: 40 }}>Art</th>
            <th style={{ width: 44 }}>Adr</th>
            <th style={{ width: 150 }}>Datenpunkt</th>
            <th style={{ width: 90 }}>Gerät</th>
            <th>Funktionstext</th>
            <th style={{ width: 120 }}>Signal</th>
            <th style={{ width: 64 }}>Brücke</th>
            <th style={{ width: 60 }}>Box</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => {
            const u = r.c.uses[0];
            const id = `${r.m.tag} ${r.c.name}`;
            return (
              <tr key={id} className={u ? "" : "is-free"}>
                <td className="mono" title={r.m.info.typ}>
                  {r.m.tag}
                </td>
                <td className="mono">{r.c.name}</td>
                <td className="mono sg-muted">{r.c.terminals.map((t) => t.id).join(", ")}</td>
                <td className="sg-muted">{r.c.kind}</td>
                <td className="mono sg-muted">{r.c.address ?? ""}</td>
                <td>
                  <Cell value={u?.dp ?? ""} col="dp" row={id} placeholder="frei" onCommit={(v) => set(r, "dp", v)} />
                </td>
                <td>{ov.native ? <span className="mono sg-muted">{u?.device ?? ""}</span> : <Cell value={u?.device ?? ""} col="geraet" row={id} onCommit={(v) => set(r, "geraet", v)} />}</td>
                <td>
                  <Cell value={u?.text ?? ""} col="text" row={id} onCommit={(v) => set(r, "text", v)} />
                </td>
                <td>
                  {ov.native ? (
                    <span className="sg-muted">{r.c.signals.find(([code]) => code === u?.signal)?.[1] ?? ""}</span>
                  ) : (
                  <select className="plc-select sps-cellsel" aria-label={`Signal ${id}`} value={u?.signal ?? ""} onChange={(e) => set(r, "signal", e.target.value)}>
                    <option value="">–</option>
                    {r.c.signals.map(([code, label]) => (
                      <option key={code} value={code}>
                        {label}
                      </option>
                    ))}
                  </select>
                  )}
                </td>
                <td>
                  {!ov.native && r.c.options.length > 0 && (
                    <select className="plc-select sps-cellsel" aria-label={`Brücke ${id}`} value={r.c.setting ?? ""} onChange={(e) => void run("plc.config", configArg(r.st.id, r.slot, r.c.name, e.target.value))}>
                      <option value="">–</option>
                      {r.c.options.map((o) => (
                        <option key={o.key} value={o.key} title={o.detail || undefined}>
                          {o.key}
                        </option>
                      ))}
                    </select>
                  )}
                </td>
                <td>
                  {ov.native ? <span className="mono sg-muted">{r.c.drawn ? `/${r.c.drawn}` : ""}</span> : <Drawn at={r.c.drawn} label={`${id} setzen`} onPlace={() => placeSymbol(r.st, r.slot, r.c.name)} />}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <Note />
    </>
  );
}
