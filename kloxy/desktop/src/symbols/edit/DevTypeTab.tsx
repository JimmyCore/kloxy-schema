import { HardwareEditor } from "./HardwareEditor";
import { useEffect, useState } from "react";
import { Btn } from "../../project/projectUi";
import { cell } from "../../shell/form";
import { addConn, allConns, confirmConns, connOfPin, estimatedCount, patchConn, partLabel, removeConn, removePart, setMain, setPinConn, shownAt, typeLabel } from "../devTypeLogic";
import type { DevTypeState } from "./useDevType";

const pad = { paddingLeft: "var(--form-pad)" };
const head = { padding: "6px var(--form-pad)", fontWeight: 600 } as const;

/**
 * Tab "Gerätetyp": the types of the catalog, the connections of the open one, its part symbols with the connection of
 * each pin, and what the check finds.
 */
export function DevTypeTab({ dt, busy, symbol, onDraw }: {
  dt: DevTypeState;
  busy: boolean;
  /** symbol selected in the library tab, offered as the next part */
  symbol: string;
  /** opens part `part` on the drawing surface */
  onDraw: (part: number) => void;
}) {
  const [maker, setMaker] = useState("");
  const [typ, setTyp] = useState("");
  const [name, setName] = useState("");
  const [article, setArticle] = useState("");
  const [part, setPart] = useState(symbol);
  useEffect(() => void dt.list(), []);
  useEffect(() => setPart(symbol), [symbol]);
  const t = dt.t;
  const v = dt.view;
  const conns = t ? allConns(t) : [];
  const shown = (conn: string) =>
    t
      ? shownAt(t, conn)
          .map(([p, pin]) => `${v?.parts[p]?.name || t.parts?.[p]?.symbol} ${pin + 1}`)
          .join(", ")
      : "";

  return (
    <div style={{ display: "grid", gridTemplateColumns: "230px 1fr 1fr", height: "100%", minHeight: 0 }}>
      <div style={{ overflow: "auto", borderRight: "1px solid var(--line)" }}>
        <table className="sg-table" style={{ tableLayout: "fixed" }}>
          <thead><tr><th style={pad}>Gerätetyp</th><th style={{ width: 44 }}>Teile</th></tr></thead>
          <tbody>
            {dt.rows.map((r) => (
              <tr key={r.id} className={t?.id === r.id ? "is-selected" : undefined} style={{ cursor: "pointer" }} onClick={() => void dt.open(r.id)}>
                <td style={{ ...pad, ...cell }} title={r.id}>{typeLabel(r)}</td>
                <td className="mono sg-muted">{r.parts}</td>
              </tr>
            ))}
            {dt.rows.length === 0 && <tr><td colSpan={2} className="sg-muted" style={pad}>Keine Gerätetypen.</td></tr>}
          </tbody>
        </table>
        <div style={{ display: "grid", gap: 4, padding: "8px var(--form-pad)" }}>
          <input className="sg-input" value={maker} placeholder="Hersteller" aria-label="Hersteller des neuen Typs" onChange={(e) => setMaker(e.target.value)} />
          <input className="sg-input" value={typ} placeholder="Typ" aria-label="Typ des neuen Typs" onChange={(e) => setTyp(e.target.value)} />
          <input className="sg-input" value={name} placeholder="Bezeichnung" aria-label="Bezeichnung des neuen Typs" onChange={(e) => setName(e.target.value)} />
          <Btn disabled={busy || !typ.trim()} onClick={() => void dt.create(maker, typ, name)}>Neuer Gerätetyp</Btn>
          <input className="sg-input" value={article} placeholder="Artikel (Typ)" aria-label="Artikel, aus dem der Typ entsteht" onChange={(e) => setArticle(e.target.value)} />
          <Btn disabled={busy || !article.trim()} onClick={() => void dt.fromArticle(article)} title="Klemmenbild, Speisung und Signal des Artikels (auch aus ETIM) als Anschlüsse, alle geschätzt">Aus Artikel</Btn>
        </div>
      </div>

      <div style={{ overflow: "auto", borderRight: "1px solid var(--line)" }}>
        {t && (
          <>
            <div style={{ ...head, ...cell }} title={t.id}>{typeLabel(t)}{dt.dirty ? " *" : ""}</div>
            <table className="sg-table" style={{ tableLayout: "fixed" }}>
              <colgroup><col style={{ width: 70 }} /><col style={{ width: 110 }} /><col /><col style={{ width: 80 }} /><col style={{ width: 28 }} /></colgroup>
              <thead><tr><th style={pad}>Anschluss</th><th>Rolle</th><th>Gezeigt</th><th>Herkunft</th><th /></tr></thead>
              <tbody>
                {t.connections.map((c, i) => (
                  <tr key={i}>
                    <td style={pad}><input className="sg-input sg-mono" value={c.name} aria-label={`Anschluss ${i + 1} Name`} onChange={(e) => dt.change(patchConn(t, i, { name: e.target.value }))} /></td>
                    <td>
                      <select className="sg-input" value={c.role ?? "other"} aria-label={`Anschluss ${c.name} Rolle`} onChange={(e) => dt.change(patchConn(t, i, { role: e.target.value }))}>
                        {(v?.roles ?? [{ key: c.role ?? "other", label: "" }]).map((r) => <option key={r.key} value={r.key}>{r.label || "–"}</option>)}
                      </select>
                    </td>
                    <td className="sg-muted" style={cell} title={shown(c.name)}>{shown(c.name) || "–"}</td>
                    <td>
                      {c.origin === "estimated" ? (
                        <button type="button" className="sg-btn" title="Wert stimmt mit dem Datenblatt: bestätigen" aria-label={`Anschluss ${c.name} bestätigen`} onClick={() => dt.change(confirmConns(t, i))}>geschätzt ✓</button>
                      ) : (
                        <span className="sg-muted">{c.origin === "data_sheet" ? "Datenblatt" : "erfasst"}</span>
                      )}
                    </td>
                    <td><button type="button" className="sg-btn sg-btn--icon" title="Anschluss entfernen" aria-label={`Anschluss ${c.name} entfernen`} onClick={() => dt.change(removeConn(t, i))}>×</button></td>
                  </tr>
                ))}
                {conns
                  .filter((c) => c.option)
                  .map((c) => (
                    <tr key={`o-${c.name}`}>
                      <td className="mono" style={pad}>{c.name}</td>
                      <td className="sg-muted" style={cell} title={`Option ${c.option}`}>{c.option}</td>
                      <td className="sg-muted" style={cell}>{shown(c.name) || "–"}</td>
                      <td />
                      <td />
                    </tr>
                  ))}
              </tbody>
            </table>
            <div style={{ padding: "6px var(--form-pad)", display: "flex", gap: 6 }}>
              <Btn onClick={() => dt.change(addConn(t))}>Anschluss hinzufügen</Btn>
              {estimatedCount(t) > 0 && (
                <Btn onClick={() => dt.change(confirmConns(t))} title="Alle geschätzten Anschlüsse, auch die der Optionen, als geprüft übernehmen">
                  Alle bestätigen ({estimatedCount(t)})
                </Btn>
              )}
            </div>
            <HardwareEditor t={t} busy={busy} change={dt.change} />
          </>
        )}
      </div>

      <div style={{ overflow: "auto", display: "grid", alignContent: "start", gap: 8, paddingBottom: 8 }}>
        {t && (
          <>
            {(t.parts ?? []).map((p, i) => (
              <div key={i}>
                <div style={{ display: "flex", gap: 6, alignItems: "center", padding: "6px var(--form-pad) 2px" }}>
                  <input type="radio" name="main-part" checked={!!p.main} title="Hauptsymbol des Satzes" aria-label={`${p.symbol} ist Hauptsymbol`} onChange={() => dt.change(setMain(t, i))} />
                  <span style={{ flex: 1, ...cell, color: v?.parts[i]?.found === false ? "var(--danger)" : undefined }} title={p.symbol}>{partLabel(p, v?.parts[i]?.name ?? "")}</span>
                  <Btn disabled={busy || v?.parts[i]?.found === false} onClick={() => onDraw(i)} title="Symbol zeichnen; Anschlüsse des Typs als Pins setzen">Zeichnen</Btn>
                  <button type="button" className="sg-btn sg-btn--icon" title="Teilsymbol entfernen" aria-label={`Teilsymbol ${p.symbol} entfernen`} onClick={() => dt.change(removePart(t, i))}>×</button>
                </div>
                <table className="sg-table" style={{ tableLayout: "fixed" }}>
                  <colgroup><col style={{ width: 70 }} /><col /><col style={{ width: 80 }} /></colgroup>
                  <tbody>
                    {(v?.parts[i]?.pins ?? []).map((pin, k) => {
                      const m = p.pins.find((x) => x.pin === k);
                      return (
                        <tr key={k}>
                          <td className="mono sg-muted" style={pad}>{pin || k + 1}</td>
                          <td>
                            <select className="sg-input sg-mono" value={connOfPin(t, i, k)} aria-label={`${p.symbol} Pin ${k + 1} Anschluss`} onChange={(e) => dt.change(setPinConn(t, i, k, e.target.value))}>
                              <option value="">–</option>
                              {conns.map((c) => <option key={c.name} value={c.name}>{c.name}</option>)}
                            </select>
                          </td>
                          <td className="sg-muted">{m?.origin === "estimated" ? "geschätzt" : ""}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            ))}
            <div style={{ display: "flex", gap: 6, padding: "0 var(--form-pad)" }}>
              <input className="sg-input sg-mono" style={{ flex: 1 }} value={part} placeholder="Symbol-Kennung" aria-label="Kennung des Teilsymbols" onChange={(e) => setPart(e.target.value)} />
              <Btn disabled={busy || !part.trim()} onClick={() => void dt.addPart(part)} title="Pins mit gleichem Namen wie ein Anschluss werden zugeordnet (geschätzt)">Teilsymbol hinzufügen</Btn>
            </div>
            <div role="status" aria-label="Prüfung des Gerätetyps" style={{ display: "grid", gap: 4, padding: "0 var(--form-pad)" }}>
              {(v?.findings ?? []).map((f, i) => <div key={i} style={{ color: "var(--danger)", lineHeight: "16px" }}>{f}</div>)}
              {v && v.findings.length === 0 && <div className="sg-muted">Keine Beanstandungen am Gerätetyp.</div>}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
