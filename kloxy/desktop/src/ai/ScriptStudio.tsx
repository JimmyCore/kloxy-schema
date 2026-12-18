import { desktopClient } from "../desktopClient";
import { useEffect, useRef, useState } from "react";
import type { Agent } from "./ipc_agents";
import { syncAi } from "./sync";

const invoke = desktopClient<{
  "Value": Info;
  "Binding": Binding;
  "Agent": Agent;
}>();

type Binding = { agent: number; name: string; trigger: string; proposal: boolean; code: string };
type Info = {
  sheetTemplate: string;
  active: [string,string][]; folder: string; files: string[]; agents: string[]; recording: boolean; last: string;
  draft: [number, string, string, string] | null; types: string; tools: string[];
};

const fresh = (agent: number): Binding => ({
  agent, name: "", trigger: "", proposal: true, code: "console.log(kx.list_pages());",
});

export function ScriptStudio({ agent, importAgent }: { agent: number; importAgent: (a: Agent) => void }) {
  const [info, setInfo] = useState<Info>();
  const [b, set] = useState(() => fresh(agent));
  const [original, remember] = useState<Binding>();
  const [output, show] = useState("");
  const [busy, wait] = useState(false);
  const [request, ask] = useState("");
  const [number, setNumber] = useState("");
  const [title, setTitle] = useState("");
  const [cursor, at] = useState(0);
  const editor = useRef<HTMLTextAreaElement>(null);
  const update = (part: Partial<Binding>) => set(prev => ({ ...prev, ...part }));
  const reload = async () => setInfo(await invoke("studio_info", { agent }));
  useEffect(() => { void reload().catch(e => show(String(e))); }, [agent]);
  const run = async (action: () => Promise<void>) => {
    wait(true);
    try { await action(); await reload(); }
    catch (e) { show(String(e)); }
    finally { wait(false); }
  };
  const prefix = b.code.slice(0, cursor).match(/kx\.(\w*)$/)?.[1];
  const matches = prefix == null ? [] : info?.tools.filter(t => t.startsWith(prefix)) ?? [];
  const complete = (name: string) => {
    const text = name + "({})";
    const start = cursor - (prefix?.length ?? 0);
    update({ code: b.code.slice(0, start) + text + b.code.slice(cursor) });
    const pos = start + text.length - 2;
    at(pos);
    requestAnimationFrame(() => { editor.current?.focus(); editor.current?.setSelectionRange(pos, pos); });
  };
  const tool = b.code.slice(0, cursor).match(/kx\.(\w+)\([^)]*$/)?.[1] ?? matches[0];
  const signature = tool && info?.types.split("\n  " + tool + "(args")[1]?.split("): any;")[0];
  const same = original?.name === b.name;
  return <fieldset className="ap-rights" disabled={busy}>
    <legend>Automationen</legend>
    <small>{info?.folder}</small>
    <div>
      <button type="button" onClick={() => { set(fresh(agent)); remember(undefined); show(""); }}>Neu</button>
      {info?.files.map(name => <button type="button" key={name} onClick={() => run(async () => {
        const file = await invoke("studio_load", { name, agent });
        remember(file); set({ ...file, agent });
        show(file.agent === agent ? "" : "Speichern weist den Auslöser diesem Agenten zu.");
      })}>{name}</button>)}
    </div>
    {info?.active.map(([name,trigger]) => <div key={name}>{name} · {trigger}{" "}
      <button type="button" onClick={() => run(async () => {
        await invoke("studio_disable", {name});
        if (b.name === name) update({trigger:""});
        show("Auslöser deaktiviert. Die Datei bleibt erhalten.");
      })}>Deaktivieren</button></div>)}
    <label>Auftrag an den Agenten
      <input className="sg-input" value={request} placeholder="Prüfe vor dem Export alle Blätter" onChange={e => ask(e.target.value)} />
    </label>
    <div>
      <button type="button" disabled={!agent || !request.trim()} onClick={() => run(async () => {
        const id = await invoke("studio_request", { agent, request });
        show("Auftrag " + id + " läuft. Nach dem Probelauf Entwurf abrufen."); await syncAi();
      })}>Entwerfen und testen</button>
      <button type="button" onClick={() => run(async () => {
        const { draft } = await invoke("studio_info", { agent });
        if (!draft) return show("Noch kein erfolgreicher Probelauf dieses Agenten.");
        set({ ...fresh(agent), name: draft[1], code: draft[2] }); remember(undefined); show(draft[3]);
      })}>Entwurf abrufen</button>
      <button type="button" onClick={() => run(async () => {
        const code = await invoke("studio_record");
        if (code != null) { set({ ...fresh(agent), code }); remember(undefined); show("Aufnahme prüfen und als Vorschlag testen."); }
        else show("Fenster schliessen, Befehle ausführen und hier die Aufnahme beenden.");
      })}>{info?.recording ? "Aufnahme beenden" : "Befehle aufnehmen"}</button>
    </div>
    <label>Dateiname ohne .ts<input className="sg-input" value={b.name} onChange={e => update({ name: e.target.value })} /></label>
    <details>
      <summary>Ohne Code · fehlendes Blatt anlegen</summary>
      <p>Nur wenn die Nummer frei ist. Ein anderer Titel unter derselben Nummer stoppt den Ablauf. Den Auslöser wählst du unten.</p>
      <label>Blattnummer<input className="sg-input" type="number" min={1} step={1} value={number} onChange={e => setNumber(e.target.value)} /></label>
      <label>Blatttitel<input className="sg-input" value={title} onChange={e => setTitle(e.target.value)} /></label>
      <button type="button" disabled={!info || !Number.isSafeInteger(Number(number)) || Number(number) < 1 || !title.trim()} onClick={() => {
        if (!info) return;
        if (b.code !== fresh(agent).code && !window.confirm("Den aktuellen Skriptentwurf durch diese Blattregel ersetzen?")) return;
        const spec = JSON.stringify({ number: Number(number), title: title.trim() });
        update({ code: info.sheetTemplate.replace("__SHEET_CONFIG__", () => spec), name: b.name || "Blatt-" + number, proposal: true });
        show("Regel vorbereitet. Als Vorschlag testen und anschliessend speichern.");
      }}>Regel vorbereiten</button>
    </details>
    <label>TypeScript · kx. für Vorschläge
      <textarea className="sg-input" ref={editor} style={{fontFamily:"monospace", width:"100%"}} rows={10} spellCheck={false}
        value={b.code} onSelect={e => at(e.currentTarget.selectionStart)}
        onChange={e => { update({code:e.target.value}); at(e.target.selectionStart); }}
        onKeyDown={e => { if (e.key === "Tab" && matches[0]) { e.preventDefault(); complete(matches[0]); } }} />
    </label>
    {matches.length > 0 && <div>{matches.slice(0, 8).map(name =>
      <button key={name} type="button" onClick={() => complete(name)}>{name}</button>)}</div>}
    {signature && <pre style={{whiteSpace:"pre-wrap"}}>{tool}(args{signature})</pre>}
    <label>Auslöser<select className="sg-input" value={b.trigger.split(":")[0]} onChange={e => update({trigger:e.target.value === "command" ? "command:" : e.target.value})}>
      <option value="">Manuell</option><option value="save">Vor dem Speichern</option><option value="sheet">Neues Blatt</option>
      <option value="export">Vor PDF-Export</option><option value="command">Nach Befehl</option>
    </select></label>
    {b.trigger.startsWith("command:") && <label>Befehl<input className="sg-input" value={b.trigger.slice(8)} placeholder="insert.net" onChange={e => update({trigger:"command:"+e.target.value})} /></label>}
    {b.trigger && <label className="sg-cb"><input type="checkbox" checked={b.proposal} onChange={e => update({proposal:e.target.checked})} />Vor Übernahme als Vorschlag prüfen</label>}
    <div>
      <button type="button" disabled={!agent} onClick={() => run(async () => {
        const result = await invoke("studio_run", {agent, code:b.code}); show(JSON.stringify(result,null,2)); await syncAi();
      })}>Als Vorschlag testen</button>
      <button type="button" disabled={!agent || !b.name.trim()} onClick={() => run(async () => {
        await invoke("studio_save", {binding:b, previous:same ? original?.code : null});
        remember(b); show("Im Firmenordner gespeichert.");
      })}>{b.trigger ? "Speichern und aktivieren" : "Im Firmenordner speichern"}</button>
    </div>
    <pre role="status" style={{whiteSpace:"pre-wrap", overflowWrap:"anywhere"}}>{output || info?.last}</pre>
    {info?.agents.map(name => <button key={name} type="button" onClick={() => run(async () =>
      importAgent(await invoke("company_agent", { name }))) }>Firmenagent {name} als Entwurf laden</button>)}
  </fieldset>;
}
