import { useCallback, useEffect, useState } from "react";
import { plant, type IoOverview } from "../ipc_plant";
import { countsText, moduleArg } from "../ioLogic";
import { Channels } from "./ControllerChannels";
import { msg, run } from "./ioCommands";
import { Section, Status, Win } from "./IoWin";

export function ModulePanel() {
  const [ov, setOv] = useState<IoOverview | null>(null);
  const [name, setName] = useState("");
  const [edit, setEdit] = useState<{ from: string; to: string } | null>(null);
  const [open, setOpen] = useState("");
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const load = useCallback(() => void plant.ioOverview().then(setOv).catch((e) => setError(msg(e))), []);
  useEffect(load, [load]);
  const act = async (arg: string) => {
    const r = await run("io.module", arg);
    setError(r.ok ? "" : r.message);
    setMessage(r.ok ? r.message : "");
    load();
    return r.ok;
  };
  const defaults = ov && ov.own.length === 0;
  return (
    <Win title="Steuergeräte (E/A-Module)" width={760}>
      <Section>Muster der Steuergeräte</Section>
      <div style={{ padding: "0 var(--form-pad) 8px", lineHeight: "18px" }}>
        {defaults ? (
          <span className="sg-muted">Keine eigenen Muster, es gelten die Vorgaben: {ov?.patterns.join(", ")}. Das erste eigene Muster ersetzt sie.</span>
        ) : (
          ov?.own.map((p) =>
            edit?.from === p ? (
              <div key={p} style={{ display: "flex", gap: 8, margin: "4px 0" }}>
                <input
                  className="sg-input sg-mono"
                  style={{ width: 180 }}
                  autoFocus
                  value={edit.to}
                  aria-label="Neues Muster"
                  onChange={(e) => setEdit({ from: p, to: e.target.value })}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && edit.to.trim()) void act(moduleArg("aendern", p, edit.to)).then((ok) => ok && setEdit(null));
                    if (e.key === "Escape") {
                      e.stopPropagation();
                      setEdit(null);
                    }
                  }}
                />
                <button type="button" className="sg-btn sg-btn--secondary" disabled={!edit.to.trim()} onClick={() => void act(moduleArg("aendern", p, edit.to)).then((ok) => ok && setEdit(null))}>Übernehmen</button>
                <button type="button" className="sg-btn sg-btn--secondary" onClick={() => setEdit(null)}>Abbrechen</button>
              </div>
            ) : (
              <div key={p} style={{ display: "flex", gap: 8, alignItems: "center", height: 28 }}>
                <span className="sg-mono" style={{ minWidth: 180 }}>{p}</span>
                <button type="button" className="sg-btn sg-btn--secondary" onClick={() => setEdit({ from: p, to: p })}>Ändern</button>
                <button type="button" className="sg-btn sg-btn--secondary" onClick={() => void act(moduleArg("entfernen", p))}>Entfernen</button>
              </div>
            ),
          )
        )}
      </div>
      <div style={{ display: "flex", gap: 8, padding: "0 var(--form-pad) 8px" }}>
        <input
          className="sg-input sg-mono"
          style={{ width: 180 }}
          value={name}
          placeholder="Name oder -A1"
          aria-label="Neues Muster"
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && name.trim()) void act(moduleArg("anlegen", name)).then((ok) => ok && setName(""));
          }}
        />
        <button type="button" className="sg-btn sg-btn--primary" disabled={!name.trim()} onClick={() => void act(moduleArg("anlegen", name)).then((ok) => ok && setName(""))}>Festlegen</button>
      </div>
      <Section>Geräte mit Kanal-Anschlüssen (DI, DO, AI, AO)</Section>
      {ov && ov.controllers.length === 0 ? (
        <div className="sg-muted" style={{ padding: "6px var(--form-pad) 12px" }}>Kein Gerät im Projekt hat Kanal-Anschlüsse wie DI1 oder AO2.</div>
      ) : (
        <table className="sg-table">
          <thead>
            <tr><th style={{ width: 90 }}>Kennzeichen</th><th>Symbol</th><th style={{ width: 52 }}>Blatt</th><th style={{ width: 210 }}>Belegung</th><th style={{ width: 120 }} /></tr>
          </thead>
          <tbody>
            {ov?.controllers.flatMap((c) => {
              const key = `${c.page}:${c.tag}`;
              const rows = [
                <tr key={key} style={{ cursor: "pointer" }} onClick={() => setOpen(open === key ? "" : key)}>
                  <td className="mono">{c.tag}</td>
                  <td>{c.name}{c.matched && <span className="sg-muted">, Steuergerät</span>}</td>
                  <td className="mono sg-muted">{c.page}</td>
                  <td className="mono sg-muted">{countsText(c)}</td>
                  <td style={{ textAlign: "right" }}>
                    {!c.matched && (
                      <button type="button" className="sg-btn sg-btn--secondary" title="Dieses Gerät als Steuergerät festlegen" onClick={(e) => { e.stopPropagation(); void act(moduleArg("anlegen", c.tag)); }}>Festlegen</button>
                    )}
                  </td>
                </tr>,
              ];
              if (open === key) rows.push(<tr key={key + "k"}><td colSpan={5} style={{ height: "auto", padding: "6px 12px" }}><Channels c={c} /></td></tr>);
              return rows;
            })}
          </tbody>
        </table>
      )}
      <Status message={message} error={error} />
    </Win>
  );
}
