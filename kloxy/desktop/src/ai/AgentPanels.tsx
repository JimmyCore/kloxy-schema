// Fenster „Agenten“: Liste links, Einstellungen des gewählten Agenten rechts (Name, Auftrag, Modell, Rechte).
// Die Regeln (Namen, nicht den letzten löschen, nicht während der Arbeit) und das Speichern liegen im Kern
// (`kxcore::ai::agents`); hier stehen nur Eingaben und Anzeige. Schlüssel gehören nicht hierher: KI-Zugang.

import { useEffect, useMemo, useState } from "react";
import { syncAi } from "./sync";
import { agents, newAgent, type Agent, type AgentRow, type AgentsOverview, type Tier } from "./ipc_agents";
import { Row } from "../project/PageDialogs";
import { closePanel } from "../shell/panels/index";
import { Btn, Note, RowAuto, Section, useAction, Win } from "../project/projectUi";

const TIERS: [Tier, string][] = [
  ["Fast", "Schnell"],
  ["Balanced", "Ausgewogen"],
  ["Strong", "Stark"],
];
const EFFORTS = ["low", "medium", "high", "xhigh", "max"];

/** Wert der Modellwahl: Anbieter (leer = Standard), Klasse (leer = stark) und festes Modell (leer = Modell der Klasse). */
const choiceKey = (a: Agent) => JSON.stringify([a.provider, a.model ? "" : a.tier ?? "", a.model]);

/** Was der Agent mit dieser Wahl benutzt (wie der Kern es auflöst). */
function resolveText(a: Agent, o: AgentsOverview): string {
  const p = o.providers.find((x) => x.id === (a.provider || o.default_provider));
  if (!p) return "Kein KI-Anbieter eingerichtet.";
  if (!p.enabled) return `KI-Anbieter „${p.name}“ ist ausgeschaltet.`;
  const tier = a.tier ?? "Strong";
  const m = a.model || p.tiers[TIERS.findIndex(([t]) => t === tier)];
  return m ? `${p.name}, ${m}` : `Für „${p.name}“ ist kein Modell der Klasse „${TIERS.find(([t]) => t === tier)?.[1]}“ eingetragen (KI-Zugang).`;
}

const scopeText = (r: AgentRow) => (r.agent.scope === "Global" ? "" : r.usable ? "Projekt" : "anderes Projekt");

export function AgentsPanel() {
  const [ov, setOv] = useState<AgentsOverview | null>(null);
  const [sel, setSel] = useState<number | "new" | null>(null);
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
  const editPerms = (patch: Partial<Agent["perms"]>) => cur && edit({ perms: { ...cur.perms, ...patch } });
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
  const modelOptions = useMemo(() => {
    if (!ov) return null;
    return (
      <>
        <optgroup label="Klasse, folgt dem Standard-Anbieter">
          <option value={JSON.stringify(["", "", ""])}>Standard (Stark)</option>
          {TIERS.map(([t, label]) => (
            <option key={t} value={JSON.stringify(["", t, ""])}>{label}</option>
          ))}
        </optgroup>
        {ov.providers
          .filter((p) => p.enabled)
          .map((p) => (
            <optgroup key={p.id} label={`Fest: ${p.name}`}>
              {TIERS.map(([t, label], i) => p.tiers[i] && <option key={t} value={JSON.stringify([p.id, t, ""])}>{`Klasse ${label} (${p.tiers[i]})`}</option>)}
              {p.models.map((m) => (
                <option key={m} value={JSON.stringify([p.id, "", m])}>{m}</option>
              ))}
            </optgroup>
          ))}
      </>
    );
  }, [ov]);
  const known = !!cur && !!ov && (modelOptions !== null) && (() => {
    const k = choiceKey(cur);
    return [["", "", ""], ...TIERS.map(([t]) => ["", t, ""]), ...ov.providers.filter((p) => p.enabled).flatMap((p) => [...TIERS.map(([t], i) => (p.tiers[i] ? [p.id, t, ""] : null)), ...p.models.map((m) => [p.id, "", m])])].some((o) => o && JSON.stringify(o) === k);
  })();

  return (
    <Win
      title="Agenten"
      width={820}
      height={500}
      error={err}
      onClose={closePanel}
      hint={info || undefined}
      footer={
        <>
          <Btn danger onClick={remove} disabled={!row || !!row.keep || busy} title={row?.keep ?? "Agent löschen"}>{confirm ? "Wirklich löschen" : "Löschen"}</Btn>
          <Btn onClick={duplicate} disabled={!row || busy}>Duplizieren</Btn>
          <Btn onClick={restore} disabled={busy} title="Gelöschte mitgelieferte Agenten zurückholen">Standardagenten zurückholen</Btn>
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary onClick={() => void save()} disabled={!dirty || busy}>{sel === "new" ? "Anlegen" : "Speichern"}</Btn>
        </>
      }
    >
      <div style={{ display: "grid", gridTemplateColumns: "230px 1fr", height: "min(470px, calc(100vh - 250px))", minHeight: 0 }}>
        <div style={{ borderRight: "1px solid var(--line)", display: "flex", flexDirection: "column", minHeight: 0 }}>
          <div className="sg-list" role="listbox" aria-label="Agenten" style={{ flex: 1, overflowY: "auto" }}>
            {sel === "new" && (
              <div className="sg-row is-selected is-focus" role="option" aria-selected>
                <span className="label">{(drafts.new ?? newAgent()).name || "Neuer Agent"}</span>
                <span className="end">neu</span>
              </div>
            )}
            {ov?.agents.map((r) => (
              <div key={r.agent.id} role="option" aria-selected={sel === r.agent.id} className={`sg-row${sel === r.agent.id ? " is-selected is-focus" : ""}`} style={r.usable ? undefined : { color: "var(--ink-muted)" }} onClick={() => setSel(r.agent.id)} title={r.agent.desc}>
                <span className="label">{(drafts[String(r.agent.id)]?.name ?? r.agent.name) || "(ohne Namen)"}{isDirty(r) ? " *" : ""}</span>
                <span className="end">{r.status !== "bereit" ? r.status : scopeText(r)}</span>
              </div>
            ))}
          </div>
          <div style={{ display: "flex", gap: 4, padding: 8, borderTop: "1px solid var(--line)" }}>
            <Btn onClick={() => { setErr(""); setInfo(""); setDrafts({ ...drafts, new: { ...newAgent(), scope: "Global" } }); setSel("new"); }} disabled={busy}>Neu</Btn>
            <Btn onClick={() => move(-1)} disabled={busy || !row || index <= 0} title="Nach oben">▲</Btn>
            <Btn onClick={() => move(1)} disabled={busy || !row || !ov || index < 0 || index >= ov.agents.length - 1} title="Nach unten">▼</Btn>
          </div>
        </div>

        <div style={{ overflowY: "auto", padding: "4px 0 8px", display: "grid", gap: 6, alignContent: "start" }}>
          {!ov && <Note>Agenten werden geladen …</Note>}
          {ov && !cur && <Note>Links einen Agenten wählen oder einen neuen anlegen.</Note>}
          {ov && cur && (
            <>
              <Row label="Name"><input className="sg-input" value={cur.name} aria-label="Name" maxLength={40} onChange={(e) => edit({ name: e.target.value })} /></Row>
              <Row label="Beschreibung"><input className="sg-input" value={cur.desc} aria-label="Beschreibung" onChange={(e) => edit({ desc: e.target.value })} /></Row>
              <Row label="Wann einsetzen"><input className="sg-input" value={cur.when} aria-label="Wann einsetzen" maxLength={300} placeholder="Ein Satz für den Leiter: wofür er diesen Agenten nimmt" onChange={(e) => edit({ when: e.target.value })} /></Row>
              <Row label="Verfügbar">
                <select
                  className="sg-input"
                  value={scopeValue}
                  aria-label="Verfügbar"
                  onChange={(e) => edit({ scope: e.target.value === "global" ? "Global" : e.target.value === "project" && ov.project ? { Project: ov.project } : cur.scope })}
                >
                  <option value="global">In jedem Schema</option>
                  <option value="project" disabled={!ov.project}>Nur in diesem Projekt{ov.project_title ? ` (${ov.project_title})` : ""}</option>
                  {scopeValue === "other" && <option value="other" disabled>Nur in einem anderen Projekt</option>}
                </select>
              </Row>
              {cur.builtin ? (
                <Note>Eingebaute Funktion: arbeitet ohne KI, der Auftrag wird nicht gebraucht.</Note>
              ) : (
                <>
                  <Section>Auftrag</Section>
                  <div style={{ padding: "0 var(--form-pad)" }}>
                    <textarea className="sg-input" rows={6} value={cur.prompt} aria-label="Auftrag" spellCheck={false} placeholder="Was soll der Agent tun? Wie soll er vorgehen, was darf er nie?" onChange={(e) => edit({ prompt: e.target.value })} style={{ height: "auto", padding: 6, resize: "vertical", font: "inherit", display: "block", lineHeight: "18px" }} />
                  </div>
                  <Section>Modell</Section>
                  <Row label="Modell">
                    <select className="sg-input" value={choiceKey(cur)} aria-label="Modell" onChange={(e) => { const [provider, tier, model] = JSON.parse(e.target.value) as [string, string, string]; edit({ provider, tier: (tier || null) as Tier | null, model }); }}>
                      {!known && <option value={choiceKey(cur)}>{cur.provider ? `${cur.provider}, ${cur.model || cur.tier || "Stark"}` : cur.model}</option>}
                      {modelOptions}
                    </select>
                  </Row>
                  <Row label="Denkstufe">
                    <select className="sg-input" value={cur.effort} aria-label="Denkstufe" onChange={(e) => edit({ effort: e.target.value })}>
                      <option value="">Standard des Modells</option>
                      {EFFORTS.map((x) => <option key={x} value={x}>{x}</option>)}
                    </select>
                  </Row>
                  <Note under>Arbeitet mit {resolveText(cur, ov)}</Note>
                </>
              )}
              {row?.problem && !cur.builtin && <Note>Nicht bereit: {row.problem}</Note>}
              <Section>Rechte</Section>
              <RowAuto label="Werkzeuge">
                <div style={{ display: "grid", gap: 4 }}>
                  <label className="sg-cb"><input type="checkbox" checked={cur.perms.read} disabled={cur.perms.draw || cur.perms.tag || cur.perms.save} onChange={(e) => editPerms({ read: e.target.checked })} />Schema lesen und prüfen</label>
                  <label className="sg-cb"><input type="checkbox" checked={cur.perms.draw} onChange={(e) => editPerms({ draw: e.target.checked })} />Zeichnen und löschen (als Vorschlag)</label>
                  <label className="sg-cb"><input type="checkbox" checked={cur.perms.tag} onChange={(e) => editPerms({ tag: e.target.checked })} />Kennzeichen, Klemmen und Kabel ändern</label>
                  <label className="sg-cb"><input type="checkbox" checked={cur.perms.save} onChange={(e) => editPerms({ save: e.target.checked })} />Speichern</label>
                  <label className="sg-cb" title="Wirkt, wenn der Internetzugang im KI-Zugang eingeschaltet ist"><input type="checkbox" checked={cur.perms.web} onChange={(e) => editPerms({ web: e.target.checked })} />Internet: im Web suchen, Datenblätter lesen</label>
                  <label className="sg-cb" title="Der Agent darf Teile seines Auftrags an andere Agenten geben (Unteraufträge)"><input type="checkbox" checked={cur.perms.delegate} onChange={(e) => editPerms({ delegate: e.target.checked })} />Unteraufträge an andere Agenten vergeben</label>
                </div>
              </RowAuto>
              <Section>Aufträge</Section>
              <Note>Aufträge: KI-Spalte › Aufträge (Strg+Umschalt+A)</Note>
              {row && row.sessions > 0 && <Note>{row.sessions} geladene{row.sessions === 1 ? "r" : ""} Auftr{row.sessions === 1 ? "ag" : "äge"}, Status: {row.status}.</Note>}
              {row?.keep && <Note>Löschen geht jetzt nicht: {row.keep}</Note>}
              {ov.file && <Note>Gespeichert in {ov.file}</Note>}
            </>
          )}
        </div>
      </div>
    </Win>
  );
}

export const AGENT_PANELS = { "ai.agents": AgentsPanel };
