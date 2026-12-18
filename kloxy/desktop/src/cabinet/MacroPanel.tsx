// Window "Makros und Netze" (insert.macro.save): save the selection as a macro or net and delete saved ones. The
// domain logic is in the core (`kxcore::macros`); here are only inputs and display.

import { useEffect, useState } from "react";
import { Generation } from "../project/panels/Generation";
import { execKernel } from "../commands/registry";
import { Row } from "../project/PageDialogs";
import { Btn, Note, Section, useAction, Win } from "../project/projectUi";
import { closePanel } from "../shell/panels/index";
import { useUi } from "../state";
import { macroClash, macroName } from "./cabinetLogic";
import { macros, type MacroInfo } from "./ipc";
import { cell } from "./panelStyle";

export function MacroPanel() {
  const [legacy, setLegacy] = useState(false);
  const selected = useUi((s) => s.selection);
  const [list, setList] = useState<MacroInfo[]>([]);
  const [name, setName] = useState("");
  const [kind, setKind] = useState<"makro" | "netz">("makro");
  const [confirm, setConfirm] = useState("");
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();
  const reload = async () => setList(await macros.list());
  useEffect(() => {
    void run(reload);
  }, []);
  if (!legacy) return <Generation back={closePanel} macros={() => setLegacy(true)} />;
  const safe = macroName(name);
  const clash = macroClash(list, kind, safe);
  const saveIt = () =>
    run(async () => {
      const r = await execKernel("insert.macro.save", `name=${safe};art=${kind}`);
      if (!r.ok) {
        setErr(r.message);
        return;
      }
      setNote(r.message);
      setName("");
      await reload();
    });
  const remove = (m: MacroInfo) =>
    run(async () => {
      setNote(await macros.remove(m.kind, m.name));
      setConfirm("");
      await reload();
    });

  return (
    <Win
      title="Makros und Netze"
      width={560}
      height={440}
      hint={note || undefined}
      error={err}
      onClose={closePanel}
      footer={<Btn onClick={closePanel}>Schliessen</Btn>}
    >
      <Section>Speichern</Section>
      <Row label="Art">
        <select className="sg-input" value={kind} aria-label="Art" onChange={(e) => setKind(e.target.value as "makro" | "netz")}>
          <option value="makro">Makro (die Auswahl)</option>
          <option value="netz">Netz (die Auswahl, sonst das ganze Blatt ohne Formular)</option>
        </select>
      </Row>
      <Row label="Name"><input className="sg-input" value={name} autoFocus placeholder="z. B. Motorabgang 3 kW" aria-label="Name" onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && safe && void saveIt()} /></Row>
      <Note under>
        {kind === "makro" ? (selected > 0 ? `${selected} Objekte gewählt.` : "Erst die Objekte wählen, die als Makro gespeichert werden sollen.") : selected > 0 ? `${selected} Objekte gewählt.` : "Nichts gewählt: das ganze Blatt ohne Formular wird als Netz gespeichert."}
        {clash ? " Ein gleichnamiger Eintrag wird ersetzt." : ""}
      </Note>
      <div className="sg-note is-under" style={{ marginTop: 4 }}>
        <Btn primary disabled={busy || !safe || (kind === "makro" && selected === 0)} onClick={() => void saveIt()} title="Das Schema bleibt unverändert; eingefügt wird mit Makro oder Netz im Menüband">Speichern</Btn>
      </div>

      <Section>Gespeichert</Section>
      <table className="sg-table" style={{ tableLayout: "fixed" }}>
        <colgroup><col /><col style={{ width: 70 }} /><col style={{ width: 80 }} /><col style={{ width: 130 }} /></colgroup>
        <tbody>
          {list.map((m) => {
            const key = `${m.kind}:${m.name}`;
            return (
              <tr key={key}>
                <td style={{ ...cell, paddingLeft: "var(--form-pad)" }} title={m.file}>{m.name}</td>
                <td>{m.kind === "makro" ? "Makro" : "Netz"}</td>
                <td className="mono">{`${Math.max(1, Math.round(m.bytes / 1024))} kB`}</td>
                <td style={{ paddingRight: "var(--form-pad)", textAlign: "right" }}>
                  {confirm === key ? (
                    <Btn danger disabled={busy} onClick={() => void remove(m)}>Wirklich löschen</Btn>
                  ) : (
                    <Btn disabled={busy} onClick={() => setConfirm(key)}>Löschen</Btn>
                  )}
                </td>
              </tr>
            );
          })}
          {list.length === 0 && <tr><td colSpan={4} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Noch nichts gespeichert.</td></tr>}
        </tbody>
      </table>
    </Win>
  );
}
