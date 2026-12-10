// Key list window (F1) and the searchable list that the settings window reuses.

import { useMemo, useState } from "react";
import { COMMANDS } from "../../commands/registry";
import { closePanel } from "../../shell/panels/index";
import { Btn, Note, Win } from "../../project/projectUi";
import { filterKeyRows, keyRows } from "../settingsLogic";

/** All key shortcuts by area, with a search field. */
export function KeysList({ height }: { height: number }) {
  const [q, setQ] = useState("");
  const rows = useMemo(() => keyRows(COMMANDS), []);
  const { shown, groups } = filterKeyRows(rows, q);
  return (
    <>
      <div style={{ padding: "0 var(--form-pad) 6px" }}>
        <input className="sg-input" autoFocus placeholder="Suchen: Taste oder Befehl" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Tastenkürzel suchen" />
      </div>
      <div style={{ height, overflow: "auto" }}>
        {groups.map((g) => (
          <div key={g}>
            <div className="sg-section" style={{ marginTop: 10 }}>{g}</div>
            {shown.filter((r) => r.group === g).map((r, i) => (
              <div key={i} title={r.tip} style={{ display: "grid", gridTemplateColumns: "1fr auto", gap: 12, alignItems: "center", minHeight: 26, padding: "0 var(--form-pad)" }}>
                <span>{r.what}</span>
                <span className="sg-key" style={{ whiteSpace: "nowrap" }}>{r.keys}</span>
              </div>
            ))}
          </div>
        ))}
        {!groups.length && <Note>Nichts gefunden.</Note>}
      </div>
    </>
  );
}

export function KeysPanel() {
  return (
    <Win title="Tastenkürzel" width={620} onClose={closePanel} footer={<Btn onClick={closePanel}>Schliessen</Btn>}>
      <KeysList height={380} />
    </Win>
  );
}
