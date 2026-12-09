import { DownloadSimple } from "@phosphor-icons/react";
import { save } from "@tauri-apps/plugin-dialog";
import { useMemo, useState } from "react";
import { core } from "../../ipc";
import { store, useUi } from "../../state";
import { ioRows, kindCounts, nextSort, type Sort, type SortKey } from "../panelsLogic";
import { Empty, jump } from "./common";

const IO_COLS: { key: SortKey; label: string; w?: number; mono?: boolean }[] = [
  { key: "controller", label: "Kanal", w: 100, mono: true },
  { key: "channel", label: "Art", w: 44 },
  { key: "anl", label: "Anlage", w: 80 },
  { key: "aggregate", label: "Aggregat", w: 150 },
  { key: "code", label: "Datenpunkt", w: 90, mono: true },
  { key: "function", label: "Funktion", w: 130 },
  { key: "device", label: "Gerät", w: 80, mono: true },
  { key: "name", label: "Benennung" },
  { key: "terminals", label: "Klemmen", w: 120, mono: true },
  { key: "page", label: "Blatt", w: 52 },
];

/** I/O table: sortable (click the head), filterable (text, controller from the list on the left), a click jumps to the sheet. */
export function IoTable() {
  const io = useUi((s) => s.io);
  const ctrl = useUi((s) => s.ioController);
  const [q, setQ] = useState("");
  const [sort, setSort] = useState<Sort>({ key: "controller", dir: 1 });
  const rows = useMemo(() => ioRows(io, ctrl, q, sort), [io, ctrl, q, sort]);
  const doExport = async () => {
    try {
      const path = await save({ title: "E/A-Liste speichern", defaultPath: "E-A-Liste.csv", filters: [{ name: "CSV (Excel)", extensions: ["csv"] }] });
      if (!path) return;
      const n = await core.ioExport(path);
      store.set({ message: `E/A-Liste gespeichert: ${n} Zeilen` });
    } catch (e) {
      store.set({ message: String(e) });
    }
  };
  if (io.length === 0) return <Empty text="Keine Datenpunkte" />;
  const counts = kindCounts(rows);
  return (
    <>
      <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "4px 12px", position: "sticky", top: 0, background: "var(--surface-1)", zIndex: 1 }}>
        <input className="sg-input" style={{ width: 220 }} placeholder="Filtern …" aria-label="E/A-Tabelle filtern" value={q} onChange={(e) => setQ(e.target.value)} />
        {ctrl && <button type="button" className="sg-btn" onClick={() => store.set({ ioController: "" })}>{ctrl} ×</button>}
        <span className="sg-muted" style={{ flex: 1 }}>{rows.length} von {io.length}, {counts}</span>
        <button type="button" className="sg-btn" onClick={() => void doExport()} title="Als CSV für Excel speichern"><DownloadSimple size={14} /> CSV</button>
      </div>
      <table className="sg-table">
        <thead>
          <tr>
            {IO_COLS.map((c) => (
              <th key={c.key} style={{ width: c.w, cursor: "pointer" }} className={sort.key === c.key ? "is-sorted" : ""} onClick={() => setSort(nextSort(sort, c.key))}>{c.label}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((r, i) => (
            <tr key={i} style={{ cursor: "pointer" }} onClick={() => jump(r.page)}>
              {IO_COLS.map((c) => (
                <td key={c.key} className={c.mono ? "mono" : ""}>{String(r[c.key])}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}
