// Window of the check pipeline ("Prüfablauf"): the steps as blocks in a list (add, remove, order, switch off), the form of the
// selected step drawn from its parameters, and a trial run on the open project. The layer switch picks what is edited, the
// company's pipeline or the project's; each step shows the layer it comes from. Every change is written at once to the file
// of the layer; the logic is in `pipelineLogic.ts`, the work in the core (`kxcore::layers`).

import { Play, Plus } from "@phosphor-icons/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { showFinding } from "../../commands/check";
import { Seg } from "../../settings/controls";
import { Btn, Win } from "../../project/projectUi";
import { closePanel } from "../../shell/panels/index";
import { useUi } from "../../state";
import { Catalogue } from "../pipeline/Catalogue";
import { Results } from "../pipeline/Results";
import { StepForm } from "../pipeline/StepForm";
import { StepList } from "../pipeline/StepList";
import { pipelineIpc, type NormFinding, type PipelineView, type Report, type Scope, type Step, type StepKind } from "../pipelineIpc";
import { addStep, dropIndex, editOf, freeId, GATES, kindOf, moveStep, nudgeStep, patchStep, removeStep, resultAt, runText, SCOPES, stepId, stepsOf, toggleTrigger, TRIGGERS, totalOf, withField } from "../pipelineLogic";
import "../pipeline.css";

/** The layer the window opens on next time. */
const memory: { scope: Scope } = { scope: "project" };

const message = (e: unknown): string => (e instanceof Error ? e.message : String(e));

export function PipelinePanel() {
  const docName = useUi((u) => u.docName);
  const docPath = useUi((u) => u.docPath);
  const [scope, setScope] = useState<Scope>(docName ? memory.scope : "company");
  const [view, setView] = useState<PipelineView | null>(null);
  const [kinds, setKinds] = useState<StepKind[]>([]);
  const [err, setErr] = useState("");
  const [selected, setSelected] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [trial, setTrial] = useState<Report | null>(null);
  const [stale, setStale] = useState(false);
  const [running, setRunning] = useState(false);
  const [name, setName] = useState<string | null>(null);
  // writes run one after the other, each on the result of the one before
  const current = useRef<PipelineView | null>(null);
  const queue = useRef<Promise<void>>(Promise.resolve());

  const load = useCallback(async (s: Scope) => {
    try {
      const v = await pipelineIpc.view(s);
      current.current = v;
      setView(v);
      setErr("");
    } catch (e) {
      setErr(message(e));
    }
  }, []);
  useEffect(() => {
    pipelineIpc.kinds().then(setKinds, (e) => setErr(message(e)));
  }, []);
  useEffect(() => {
    memory.scope = scope;
    setTrial(null);
    setAdding(false);
    void load(scope);
  }, [scope, docPath, load]);

  const enqueue = (job: (cur: PipelineView) => Promise<PipelineView>, after?: () => void) => {
    queue.current = queue.current.then(async () => {
      const cur = current.current;
      if (!cur) return;
      try {
        const v = await job(cur);
        current.current = v;
        setView(v);
        setStale(true);
        setErr("");
        after?.();
      } catch (e) {
        setErr(message(e));
        await load(cur.scope as Scope);
      }
    });
  };
  const changeSteps = (f: (steps: Step[]) => Step[], select?: string | null) =>
    enqueue(
      (cur) => pipelineIpc.save(cur.scope as Scope, editOf(cur, f(stepsOf(cur)))),
      () => select !== undefined && setSelected(select),
    );
  const changeHead = (f: (cur: PipelineView) => Partial<Pick<PipelineView, "name" | "triggers" | "gate">>) => enqueue((cur) => pipelineIpc.save(cur.scope as Scope, { ...editOf(cur, stepsOf(cur)), ...f(cur) }));

  const steps = view ? stepsOf(view) : [];
  const sel = view?.steps.find((s) => s.id === selected) ?? view?.steps[0] ?? null;
  const editable = !!view?.editable;

  const run = async () => {
    setRunning(true);
    setErr("");
    try {
      await queue.current;
      setTrial(await pipelineIpc.trial(scope));
      setStale(false);
    } catch (e) {
      setErr(message(e));
    } finally {
      setRunning(false);
    }
  };
  const jump = (f: NormFinding) => {
    closePanel();
    showFinding({ page: f.page, objs: f.objs, at: f.at });
  };
  const pick = (kind: StepKind) => {
    setAdding(false);
    changeSteps((list) => addStep(list, kind.run), freeId(steps, kind.run));
  };
  const remove = (id: string) => {
    const at = steps.findIndex((s) => stepId(s) === id);
    const next = steps[at + 1] ?? steps[at - 1];
    changeSteps((list) => removeStep(list, id), next ? stepId(next) : null);
  };
  const found = (i: number): number | null => {
    const r = trial && !stale ? resultAt(trial, steps, i) : null;
    return r && r.status === "ran" ? totalOf(r.counts) : null;
  };

  const footer = (
    <>
      <div className={`st-status${err ? " is-error" : ""}`} role={err ? "alert" : undefined} title={err || view?.why_not}>
        {err || view?.why_not || ""}
      </div>
      {view?.exists && editable && (
        <Btn onClick={() => enqueue((cur) => pipelineIpc.clear(cur.scope as Scope), () => setSelected(null))} title="Löscht die Datei dieser Ebene: der Ablauf ist dann, was die Ebene darunter gibt">
          Ebene zurücksetzen
        </Btn>
      )}
      <Btn onClick={closePanel}>Schliessen</Btn>
    </>
  );
  if (!view) {
    return (
      <Win title="Prüfablauf" width={1040} height={640} footer={footer} onClose={closePanel} bare>
        <div className="st-empty">{err || "Lädt …"}</div>
      </Win>
    );
  }
  const profileLabel = view.profile_in_use ? (view.profiles.find((p) => p.id === view.profile_in_use)?.label ?? view.profile_in_use) : "keines";
  return (
    <Win title="Prüfablauf" width={1040} height={640} footer={footer} onClose={closePanel} bare>
      <div className="pl-win">
        <div className="pl-head">
          <Seg label="Ebene" value={scope} options={SCOPES.map((s) => ({ value: s.id, label: s.label }))} onChange={setScope} />
          <input
            className="sg-input pl-name"
            aria-label="Name des Ablaufs"
            title="Name des Ablaufs in den Berichten"
            value={name ?? view.name}
            disabled={!editable}
            onChange={(e) => setName(e.target.value)}
            onBlur={() => {
              if (name !== null && name.trim() !== view.name) changeHead(() => ({ name: name.trim() }));
              setName(null);
            }}
            onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
          />
          <label className="pl-profile" title="Der Ablauf baut auf den Schritten dieses Profils auf">
            <span>Profil</span>
            <select className="sg-input" aria-label="Profil" disabled={!editable} value={view.profile} onChange={(e) => enqueue((cur) => pipelineIpc.profile(cur.scope as Scope, e.target.value))}>
              <option value="">{scope === "project" ? `Wie die Firma (${profileLabel})` : "Keines"}</option>
              {view.profiles.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.label}
                </option>
              ))}
            </select>
          </label>
          <span className="pl-grow" />
          <Btn primary onClick={() => void run()} disabled={running || !docName} title={docName ? `Den Ablauf der Ebene ${SCOPES.find((s) => s.id === scope)?.label} auf dem offenen Projekt laufen lassen; der Bericht wird nicht behalten` : "Kein Schema geöffnet"}>
            <Play size={14} weight="fill" aria-hidden /> Probelauf
          </Btn>
        </div>
        <div className="pl-head pl-head2">
          <span className="pl-cap">Läuft bei</span>
          <div className="sg-seg" role="group" aria-label="Läuft bei">
            {TRIGGERS.map((t) => {
              const on = view.triggers.includes(t.id);
              return (
                <span key={t.id} role="button" tabIndex={editable ? 0 : -1} className={`sg-toggle${on ? " is-on" : ""}`} aria-pressed={on} aria-disabled={!editable || undefined} title={t.title} onClick={() => editable && changeHead((cur) => ({ triggers: toggleTrigger(cur.triggers, t.id) }))} onKeyDown={(e) => editable && (e.key === "Enter" || e.key === " ") && (e.preventDefault(), changeHead((cur) => ({ triggers: toggleTrigger(cur.triggers, t.id) })))}>
                  {t.label}
                </span>
              );
            })}
          </div>
          <span className="pl-cap">Rot ab</span>
          <Seg label="Rot ab" value={view.gate.red_from ?? ""} disabled={!editable} options={GATES.map((g) => ({ value: g.value, label: g.label }))} onChange={(v) => changeHead(() => ({ gate: { red_from: v === "" ? null : v } }))} />
          <span className="pl-grow" />
          <span className="pl-cap" title="Gilt im Projekt und in der Firma, so wie die Datei der Ebene es sagt">{view.exists ? "Datei der Ebene vorhanden" : "Ebene ohne eigene Datei"}</span>
        </div>
        <div className="pl-body">
          <div className="pl-list">
            <div className="pl-list-rows">
              <StepList
                steps={view.steps}
                kinds={kinds}
                scope={scope}
                selected={sel?.id ?? null}
                editable={editable}
                found={found}
                onSelect={setSelected}
                onToggle={(id, on) => changeSteps((list) => patchStep(list, id, (s) => withField(s, "enabled", on)))}
                onNudge={(id, by) => changeSteps((list) => nudgeStep(list, id, by))}
                onMove={(id, over) => changeSteps((list) => moveStep(list, id, dropIndex(list, id, over)))}
                onRemove={remove}
              />
            </div>
            <div className="pl-list-foot">
              <Btn onClick={() => setAdding(true)} disabled={!editable || kinds.length === 0} title="Eine Regel oder eine Gruppe von Regeln als Schritt hinzufügen">
                <Plus size={14} aria-hidden /> Schritt hinzufügen
              </Btn>
            </div>
            {adding && <Catalogue kinds={kinds} onPick={pick} onClose={() => setAdding(false)} />}
          </div>
          <div className="pl-side">
            {sel ? (
              <StepForm view={sel} kind={kindOf(kinds, sel.step.run)} kinds={kinds} editable={editable} onChange={(s) => changeSteps((list) => patchStep(list, sel.id, () => s))} />
            ) : (
              <div className="pl-form pl-empty">Kein Schritt gewählt</div>
            )}
            <div className="pl-run">
              <div className="pl-run-head">
                <span className="pl-run-title">Probelauf</span>
                <span className="pl-run-sum">{trial ? `${runText(trial)}${stale ? ", veraltet" : ""}` : ""}</span>
              </div>
              <div className="pl-run-body">{trial ? <Results report={trial} stale={stale} kinds={kinds} onJump={jump} /> : <div className="pl-empty">{docName ? "Noch kein Probelauf" : "Kein Schema geöffnet"}</div>}</div>
            </div>
          </div>
        </div>
      </div>
    </Win>
  );
}
