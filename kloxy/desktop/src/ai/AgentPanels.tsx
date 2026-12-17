// Fenster „Agenten“: Liste links, Einstellungen des gewählten Agenten rechts (Name, Auftrag, Modell, Rechte).
// Die Regeln (Namen, nicht den letzten löschen, nicht während der Arbeit) und das Speichern liegen im Kern
// (`kxcore::ai::agents`); hier stehen nur Eingaben und Anzeige. Schlüssel gehören nicht hierher: KI-Zugang.

import { ArrowDown, ArrowUp, MagnifyingGlass, Plus, UsersThree } from "@phosphor-icons/react";
import { store } from "../state";
import { ChoicePicker } from "../design/ChoicePicker";
import { ScriptStudio } from "./ScriptStudio";
import { AgentModel } from "./AgentModel";
import { shortModel } from "./chat/status";
import { useEffect, useState } from "react";
import { syncAi } from "./sync";
import { agents, newAgent, type Agent, type AgentRow, type AgentsOverview } from "./ipc_agents";
import { closePanel } from "../shell/panels/index";
import { Btn, useAction, Win } from "../project/projectUi";

const scopeText = (r: AgentRow) => (r.agent.scope === "Global" ? "" : r.usable ? "Schema" : "anderes Schema");

export function AgentsPanel() {
  const [ov, setOv] = useState<AgentsOverview | null>(null);
  const [sel, setSel] = useState<number | "new" | null>(store.get().agent);
  const [tab, setTab] = useState("Profil");
  const [filter, setFilter] = useState("");
  const [drafts, setDrafts] = useState<Record<string, Agent>>({});
  const [confirm, setConfirm] = useState(false);
  const [info, setInfo] = useState("");
  const { err, setErr, busy, run } = useAction();

  const load = async () => {
    const o = await agents.overview();
    setOv(o);
    setSel((s) => (s === "new" || (s !== null && o.agents.some((r) => r.agent.id === s)) ? s : o.agents.find((r) => r.usable)?.agent.id ?? o.agents[0]?.agent.id ?? null));
  };
  useEffect(() => {
    void load().catch((e) => setErr(String(e)));
  }, []);
  // Wechsel der Auswahl nimmt eine halbe Löschabfrage zurück
  useEffect(() => setConfirm(false), [sel]);

  const row = ov && typeof sel === "number" ? ov.agents.find((r) => r.agent.id === sel) : undefined;
  const key = String(sel);
  const cur: Agent | null = sel === "new" ? drafts.new ?? newAgent() : drafts[key] ?? row?.agent ?? null;
  const dirty = sel === "new" || (!!row && !!drafts[key] && JSON.stringify(drafts[key]) !== JSON.stringify(row.agent));
  const isDirty = (r: AgentRow) => !!drafts[String(r.agent.id)] && JSON.stringify(drafts[String(r.agent.id)]) !== JSON.stringify(r.agent);

  const edit = (patch: Partial<Agent>) => cur && setDrafts({ ...drafts, [key]: { ...cur, ...patch } });
  const editPerms = (patch: Partial<Agent["perms"]>) => {
    if (!cur) return;
    const perms = { ...cur.perms, ...patch };
    if (perms.draw || perms.tag || perms.save) perms.read = true;
    edit({ perms });
  };
  const dropDraft = (k: string) => {
    const { [k]: _gone, ...rest } = drafts;
    setDrafts(rest);
  };

  /** Aktion im Kern; danach immer Liste und Chat-Spalte nachführen, auch bei Fehlern („gilt, aber nicht gespeichert“). */
  const act = (f: () => Promise<void>) =>
    run(async () => {
      setInfo("");
      try {
        await f();
      } finally {
        await load().catch(() => undefined);
        void syncAi();
      }
    });

  const save = () =>
    cur &&
    act(async () => {
      if (sel === "new") {
        const id = await agents.create(cur);
        dropDraft("new");
        setSel(id);
        setInfo(`„${cur.name.trim()}“ angelegt.`);
      } else {
        await agents.update(cur);
        dropDraft(key);
        setInfo("Gespeichert.");
      }
    });
  const duplicate = () =>
    row &&
    act(async () => {
      const id = await agents.duplicate(row.agent.id);
      setSel(id);
      setInfo("Kopie angelegt.");
    });
  const remove = () => {
    if (!row) return;
    if (!confirm) return setConfirm(true);
    setConfirm(false);
    void act(async () => {
      await agents.remove(row.agent.id);
      dropDraft(key);
      setSel(null);
      setInfo(`„${row.agent.name}“ gelöscht.`);
    });
  };
  const move = (d: -1 | 1) => {
    if (!ov || !row) return;
    const i = ov.agents.findIndex((r) => r.agent.id === row.agent.id);
    if (i + d < 0 || i + d >= ov.agents.length) return;
    void act(() => agents.move(row.agent.id, i + d));
  };
  const restore = () =>
    void act(async () => {
      const n = await agents.restoreStandard();
      setInfo(n ? `${n} Standardagent${n === 1 ? "" : "en"} zurückgeholt.` : "Alle Standardagenten sind da.");
    });

  const index = ov && row ? ov.agents.findIndex((r) => r.agent.id === row.agent.id) : -1;
  const scopeValue = !cur ? "global" : cur.scope === "Global" ? "global" : ov && typeof cur.scope === "object" && cur.scope.Project === ov.project ? "project" : "other";
  const tabs = cur?.builtin ? ["Profil", "Rechte"] : ["Profil", "Modell", "Rechte", "Skripte"];
  const active = tabs.includes(tab) ? tab : tabs[0];
  const filtered = ov?.agents.filter(r => [r.agent.name, r.agent.desc, r.model].join(" ").toLowerCase().includes(filter.trim().toLowerCase()));
  return (
    <Win title="Agenten" icon={<UsersThree size={17} />} width={956} height={574} room={168} bare
      error={err} onClose={closePanel} hint={info || undefined}
      footer={<>
        <Btn danger onClick={remove} disabled={!row || !!row.keep || busy} title={row?.keep ?? "Agent löschen"}>{confirm ? "Wirklich löschen" : "Löschen"}</Btn>
        <Btn onClick={duplicate} disabled={!row || busy}>Duplizieren</Btn>
        <span style={{ flex: 1 }} />
        <Btn onClick={closePanel}>Schliessen</Btn>
        <Btn primary onClick={() => void save()} disabled={!dirty || busy}>{sel === "new" ? "Anlegen" : "Speichern"}</Btn>
      </>}>
      <div className="ap">
        <aside>
          <label className="ac-search"><MagnifyingGlass size={15} /><input type="search" value={filter} aria-label="Agenten suchen" placeholder="Agenten suchen …" onChange={e => setFilter(e.target.value)} /></label>
          <div className="ap-list">
            {drafts.new && <button type="button" aria-pressed={sel === "new"} onClick={() => setSel("new")}>{drafts.new.name || "Neuer Agent"} *</button>}
            {filtered?.map(r => (
              <button type="button" key={r.agent.id} aria-pressed={sel === r.agent.id} onClick={() => setSel(r.agent.id)} title={r.agent.desc}>
                <span>{(drafts[String(r.agent.id)] ?? r.agent).name || "Ohne Namen"}{isDirty(r) ? " *" : ""}</span>
                <small>{[scopeText(r), r.agent.builtin ? "Integriert" : shortModel(r.model)].filter(Boolean).join(" · ")}</small>
              </button>
            ))}
            {filtered?.length === 0 && <div className="ac-caption">Keine Treffer</div>}
          </div>
          <div className="ap-actions">
            <button type="button" onClick={() => {
              setInfo(""); setErr(""); setFilter(""); setTab("Profil");
              if (!drafts.new) setDrafts({ ...drafts, new: newAgent() });
              setSel("new");
            }} disabled={busy}><Plus size={14} /> Neuer Agent</button>
            <button type="button" onClick={() => move(-1)} disabled={busy || !row || index <= 0} aria-label="Nach oben"><ArrowUp size={14} /></button>
            <button type="button" onClick={() => move(1)} disabled={busy || !row || !ov || index >= ov.agents.length - 1} aria-label="Nach unten"><ArrowDown size={14} /></button>
          </div>
          <button type="button" className="ap-restore" onClick={restore} disabled={busy}>Standardagenten wiederherstellen</button>
        </aside>
        {cur && ov ? (
          <section>
            <header>
              <div><h2>{cur.name || "Neuer Agent"}</h2>
                <span>{row?.problem ? "Einrichtung prüfen" : row?.status ?? "Entwurf"}</span>
              </div>
              <nav aria-label="Agenteneinstellungen">
                {tabs.map(name => <button key={name} type="button" aria-pressed={name === active} onClick={() => setTab(name)}>{name}</button>)}
              </nav>
            </header>
            <div key={key + active} className="ap-detail">
              {active === "Profil" && (
                <div className="ap-form">
                  <label>Name<input className="sg-input" value={cur.name} maxLength={40} onChange={e => edit({name: e.target.value})} /></label>
                  <label>Verfügbar
                    <ChoicePicker label="Verfügbar"
                      value={scopeValue === "global" ? "In jedem Schema" : scopeValue === "other" ? "Nur in einem anderen Schema" : "Nur in diesem Schema"}
                      items={[
                        { id: "global", label: "In jedem Schema", selected: scopeValue === "global", pick: () => edit({ scope: "Global" }) },
                        ...(ov.project ? [{ id: "project", label: "Nur in diesem Schema", hint: ov.project_title || undefined,
                          selected: scopeValue === "project", pick: () => edit({ scope: { Project: ov.project! } }) }] : []),
                      ]} />
                  </label>
                  <label className="ap-wide">Beschreibung<input className="sg-input" value={cur.desc} onChange={e => edit({desc: e.target.value})} /></label>
                  <label className="ap-wide">Wann einsetzen<input className="sg-input" value={cur.when} maxLength={300} placeholder="Für welche Aufgaben soll der Leiter diesen Agenten wählen?" onChange={e => edit({when: e.target.value})} /></label>
                  {!cur.builtin && <label className="ap-wide">Anweisungen
                    <textarea className="sg-input" rows={6} value={cur.prompt} aria-label="Auftrag" spellCheck={false} placeholder="Was soll der Agent tun?" onChange={e => edit({prompt: e.target.value})} />
                  </label>}
                </div>
              )}
              {active === "Skripte" && <ScriptStudio agent={cur.id} importAgent={a => {
                setDrafts({ ...drafts, new: a }); setSel("new"); setTab("Profil"); setFilter("");
              }} />}
              {active === "Modell" && <AgentModel agent={cur} overview={ov} edit={edit} />}
              {active === "Rechte" && <div className="ap-rights">
                <label className="sg-cb"><input type="checkbox" checked={cur.work === "engineering"} onChange={e => edit({ work: e.target.checked ? "engineering" : "all" })} />Nur Engineering ohne Stammdatenpflege</label>
                {(["tools", "typicals"] as const).map(key => <div key={key}>
                  <label className="sg-cb"><input type="checkbox" checked={cur[key] != null}
                    onChange={e => edit({ [key]: e.target.checked ? [] : null })} />
                    {key === "tools" ? "Werkzeuge einschränken" : "Typicals einschränken"}</label>
                  {cur[key] != null && <label>Namen mit Komma trennen (leer sperrt alle)
                    <input className="sg-input" value={cur[key].join(",")} onChange={e => edit({ [key]: e.target.value.split(",") })} /></label>}
                </div>)}
                <label className="sg-cb"><input type="checkbox" checked={cur.perms.read} disabled={cur.perms.draw || cur.perms.tag || cur.perms.save} onChange={(e) => editPerms({ read: e.target.checked })} />Schema lesen und prüfen</label>
                  <label className="sg-cb"><input type="checkbox" checked={cur.perms.draw} onChange={(e) => editPerms({ draw: e.target.checked })} />Zeichnen und löschen (als Vorschlag)</label>
                  <label className="sg-cb"><input type="checkbox" checked={cur.perms.tag} onChange={(e) => editPerms({ tag: e.target.checked })} />Kennzeichen, Klemmen und Kabel ändern</label>
                  <label className="sg-cb"><input type="checkbox" checked={cur.perms.save} onChange={(e) => editPerms({ save: e.target.checked })} />Speichern</label>
                  <label className="sg-cb" title="Wirkt, wenn der Internetzugang im KI-Zugang eingeschaltet ist"><input type="checkbox" checked={cur.perms.web} onChange={(e) => editPerms({ web: e.target.checked })} />Im Web suchen und Datenblätter lesen</label>
                  <label className="sg-cb" title="Der Agent darf Teile seines Auftrags an andere Agenten geben (Unteraufträge)"><input type="checkbox" checked={cur.perms.delegate} onChange={(e) => editPerms({ delegate: e.target.checked })} />Unteraufträge an andere Agenten vergeben</label>
              </div>}
              {row?.problem && !cur.builtin && <p className="ap-note">{row.problem}</p>}
            </div>
          </section>
        ) : <div className="ap-detail">{ov ? "Agent auswählen oder anlegen" : "Agenten werden geladen …"}</div>}
      </div>
    </Win>
  );
}

export const AGENT_PANELS = { "ai.agents": AgentsPanel };
