import type { ReactNode } from "react";
import type { DeviceType, BusAmount, Plug, Slot } from "../ipcDevType";

const grid = { display: "grid", gap: 6, minWidth: 0 } as const;
type Patch<T> = (patch: Partial<T>) => void;

function Rows<T extends object>({ title, add, rows = [], empty, change, children }: {
  title: string;
  add: string;
  rows?: T[];
  empty: T;
  change: (rows: T[]) => void;
  children: (row: T, patch: Patch<T>) => ReactNode;
}) {
  return <section style={grid}>
    <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
      <strong>{title}</strong>
      <button type="button" className="sg-btn sg-btn--secondary" onClick={() => change([...rows, empty])}>+ {add}</button>
    </div>
    {rows.map((row, i) => (
      <div key={i} role="group" aria-label={add + " " + (i + 1)} style={{ display: "flex", gap: 4, alignItems: "end" }}>
        <div style={{ ...grid, flex: 1, gridTemplateColumns: "repeat(auto-fit, minmax(min(108px, 100%), 1fr))" }}>
          {children(row, patch => change(rows.map((r, j) => j === i ? { ...r, ...patch } : r)))}
        </div>
        <button type="button" className="sg-btn sg-btn--icon" aria-label={add + " " + (i + 1) + " entfernen"} onClick={() => change(rows.filter((_, j) => i !== j))}>×</button>
      </div>
    ))}
  </section>;
}

function text(label: string, value: string | undefined, set: (s: string) => void, hint?: string) {
  return <label style={grid}>{label}<input className="sg-input" style={{ minWidth: 0 }} value={value ?? ""} placeholder={hint} onChange={e => set(e.target.value)} /></label>;
}

function amount(label: string, value: number, max: number, set: (n: number) => void) {
  return <label style={grid}>{label}<input className="sg-input sg-mono" style={{ minWidth: 0 }} inputMode="numeric" value={value || ""} placeholder="0"
    onChange={e => {
      const raw = e.target.value;
      if (/^\d*$/.test(raw) && Number(raw) <= max) set(Number(raw));
    }} /></label>;
}

function list(label: string, values: string[] = [], set: (values: string[]) => void, hint: string) {
  return text(label, values.join(";"), s => set(s ? s.split(";") : []), hint);
}

export function HardwareEditor({ t, change, busy }: { t: DeviceType; change: (t: DeviceType) => void; busy: boolean }) {
  const patch = (fields: Partial<DeviceType>) => change({ ...t, ...fields });
  const mount = t.mounts_on;
  const bus = (title: string, field: "budgets" | "bus_load") => (
    <Rows<BusAmount> title={title} add="Bus" rows={t[field]} empty={{ bus: "", ma: 0 }} change={rows => patch({ [field]: rows })}>
      {(r, set) => <>
        {text("Bus", r.bus, bus => set({ bus }), "+5V")}
        {amount("Strom (mA)", r.ma, 4294967295, ma => set({ ma }))}
      </>}
    </Rows>
  );
  return <fieldset disabled={busy} style={{ ...grid, gap: 14, padding: "10px var(--form-pad)", margin: 0, border: 0, borderTop: "1px solid var(--line)" }}>
    <legend>Montage und Steckplätze</legend>
    <Rows title="Montageplätze" add="Platz" rows={t.places} empty={{ name: "", count: 1 }} change={places => patch({ places })}>
      {(r, set) => <>
        {text("Platz", r.name, name => set({ name }), "seitlich")}
        {amount("Anzahl", r.count, 255, count => set({ count }))}
      </>}
    </Rows>
    <div style={grid}>
      <label><input type="checkbox" checked={!!mount} onChange={e => patch({ mounts_on: e.target.checked ? { carriers: [], place: "" } : undefined })} /> Anbauteil</label>
      {mount && <>
        {list("Träger (Typ oder ID, mit ; trennen)", mount.carriers, carriers => patch({ mounts_on: { ...mount, carriers } }), "QS40;QS63")}
        {text("Montageplatz", mount.place, place => patch({ mounts_on: { ...mount, place } }), "seitlich")}
      </>}
    </div>
    <Rows<Plug> title="Steckverbinder" add="Stecker" rows={t.plugs} empty={{ name: "", typ: "", poles: 0 }} change={plugs => patch({ plugs })}>
      {(r, set) => <>
        {text("Name", r.name, name => set({ name }), "X1")}
        {text("Steckertyp", r.typ, typ => set({ typ }))}
        {amount("Pole", r.poles, 65535, poles => set({ poles }))}
        {text("Kodierung", r.coding, coding => set({ coding }))}
        {text("Gegenstück", r.mate, mate => set({ mate }))}
      </>}
    </Rows>
    <Rows<Slot> title="Steckplätze" add="Steckplatz" rows={t.slots} empty={{ name: "", takes: [] }} change={slots => patch({ slots })}>
      {(r, set) => <>
        {text("Steckplatz", r.name, name => set({ name }), "0")}
        {list("Kartenarten (mit ; trennen)", r.takes, takes => set({ takes }), "Alle Kartenarten")}
      </>}
    </Rows>
    {bus("Busbudget", "budgets")}
    {text("Eigene Kartenart", t.card_kind, card_kind => patch({ card_kind }), "z. B. E/A")}
    {bus("Buslast der Karte", "bus_load")}
  </fieldset>;
}
