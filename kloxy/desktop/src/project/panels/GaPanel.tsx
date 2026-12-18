import { useEffect, useState } from "react";
import { desktopClient } from "../../desktopClient";
import { save } from "@tauri-apps/plugin-dialog";
import { closePanel } from "../../shell/panels/open";
import { showSymbol } from "../../plant/DeviceTree";
import type { CommandOut } from "../../ipc";
import { afterChange, Btn, useAction, Win } from "../projectUi";

const invoke = desktopClient<{
  "kxproject :: Id < kxproject :: Plant >": number;
  "kxdocs :: ga :: Board": Board;
  "CommandOut": CommandOut;
  "Protocol": Protocol;
}>();

type ResultRow = { state: "open" | "passed" | "failed"; tester: string; actual: string; note: string; date: string };
type Test = { id: string; subject: string; expected: string; action: string; result: ResultRow; outdated: boolean };
type Protocol = { code: string; plant: number; tests: Test[] };
type Network = { page: number; symbol: number; aggregates: string[]; medium: string; arrows: unknown[]; electrical: [number, number][] };
type Board = { protocol: Protocol; networks: Network[] };
const input = { minWidth: 0, width: "100%" };

export function GaPanel() {
  const [plants, setPlants] = useState<[number, string][]>([]);
  const [board, setBoard] = useState<Board>();
  const [draft, setDraft] = useState<Protocol>();
  const [note, setNote] = useState("");
  const { busy, err, run } = useAction();
  const load = async (id: number) => {
    setBoard(await invoke("ga_board", { id }));
    setDraft(undefined);
  };
  useEffect(() => { void run(async () => {
    const options = await invoke("ga_plants");
    setPlants(options);
    if (options.length) await load(options[0][0]);
  }); }, []);
  const current = draft ?? board?.protocol;
  const locked = busy || !!draft;
  const patch = (id: string, values: Partial<ResultRow>) => {
    if (current) setDraft({ ...current, tests: current.tests.map(t => t.id === id ? { ...t, result: { ...t.result, ...values } } : t) });
  };
  const commit = () => run(async () => {
    if (!draft || !board) return;
    const result = await invoke("ga_save", { previous: board.protocol, returned: draft });
    if (!result.ok) throw Error(result.message);
    await afterChange(result);
    await load(draft.plant);
    setNote(result.message);
  });
  const exportFile = (kind: string) => run(async () => {
    if (!current) return;
    const ext = kind === "protocol" ? "json" : "zip";
    const path = await save({ defaultPath: kind + "-" + current.plant + "." + ext, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
    if (path) {
      await invoke("ga_export", { id: current.plant, kind, path });
      setNote(kind === "built" ? "Kopie gespeichert · " + path + " · Archiv neben der Projektdatei im Ordner .as-built, Anlage " + current.plant : "Gespeichert · " + path);
    }
  });
  const read = (file: File) => run(async () => {
    if (!board) return;
    const result = await invoke("ga_return", { previous: board.protocol, text: await file.text() });
    setDraft(result);
    setNote("Rücklauf prüfen und anschliessend speichern.");
  });
  const jump = (page: number, sym: number) => { closePanel(); void showSymbol(page, sym); };
  const tests = current?.tests ?? [];
  const passed = tests.filter(t => t.result.state === "passed").length;
  return <Win title="Gebäudeautomation · Inbetriebnahme" width={1120} height={780} hint={note} error={err}
    onClose={() => { if (!busy && (!draft || window.confirm("Ungespeicherte Prüfergebnisse verwerfen?"))) closePanel(); }}
    footer={<>
      <Btn disabled={locked || !tests.length} onClick={() => void exportFile("hmi")}>HMI-Paket</Btn>
      <Btn disabled={locked || !tests.length} onClick={() => void exportFile("protocol")}>Prüfprotokoll</Btn>
      <label>Rücklauf <input style={{ width: 185 }} disabled={locked || !current} type="file" accept=".json" onChange={e => {
        const f = e.target.files?.[0]; e.target.value = ""; if (f) void read(f);
      }} /></label>
      <Btn disabled={locked || !passed || passed !== tests.length} onClick={() => void exportFile("built")}>As-built</Btn>
      <span style={{ flex: 1 }} />
      <Btn disabled={busy || !draft} onClick={() => setDraft(undefined)}>Verwerfen</Btn>
      <Btn primary disabled={busy || !draft} onClick={() => void commit()}>Prüfstand speichern</Btn>
    </>}>
    <select className="sg-input" aria-label="Anlage" disabled={locked} value={current?.plant ?? ""} onChange={e => { const id = Number(e.target.value); void run(() => load(id)); }}>
      {plants.map(([id, label]) => <option key={id} value={id}>{label}</option>)}
    </select>
    {!plants.length && !busy && <p>Im Projekt zuerst eine Anlage erfassen.</p>}
    <h3>Prinzipschema und Stromlaufplan</h3>
    {!board?.networks.length && <p>Keine verknüpften Leitungen. Prinzipgeräte über AKS oder als Teilsymbol mit der Anlage verbinden.</p>}
    {board?.networks.map((n, i) => <div key={i} style={{ display: "flex", gap: 8, padding: 4, alignItems: "center" }}>
      <Btn disabled={locked} onClick={() => jump(n.page, n.symbol)}>Prinzip {n.page}</Btn>
      {n.medium || "Medium fehlt"} · {n.arrows.length} Flusspfeile · {n.aggregates.join(", ")}
      {n.electrical.map(([page, sym]) => <Btn key={sym} disabled={locked} onClick={() => jump(page, sym)}>Schema {page}</Btn>)}
    </div>)}
    <h3>Prüfpunkte · {passed} von {tests.length} bestanden</h3>
    {tests.map(t => <fieldset key={t.id} disabled={busy} style={{ border: "1px solid var(--line)", marginBottom: 12, padding: 12 }}>
      <legend>{t.subject} {t.outdated && "· erneut prüfen"}</legend>
      <p>{t.action} · Soll {t.expected}</p>
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1.5fr 1fr 1fr 1.5fr", gap: 8 }}>
        <label>Ergebnis<select style={input} className="sg-input" value={t.result.state} onChange={e => patch(t.id, { state: e.target.value as ResultRow["state"] })}>
          <option value="open">Offen</option><option value="passed">Bestanden</option><option value="failed">Mangel</option>
        </select></label>
        {(["actual", "tester", "date", "note"] as const).map((k, i) => <label key={k}>{["Istwert", "Prüfer", "Datum", "Notiz / Mangel"][i]}
          <input className="sg-input" style={input} type={k === "date" ? "date" : "text"} value={t.result[k]} onChange={e => patch(t.id, { [k]: e.target.value })} />
        </label>)}
      </div>
    </fieldset>)}
  </Win>;
}
