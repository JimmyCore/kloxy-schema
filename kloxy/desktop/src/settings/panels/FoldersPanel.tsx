// Window "Ordner der Blätter": an own folder tree over the sheets, with smart folders that follow a rule.

import { useEffect, useState } from "react";
import { execKernel } from "../../commands/registry";
import { view } from "../../state";
import { closePanel } from "../../shell/panels/index";
import { Btn, Note, Section, useAction, Win } from "../../project/projectUi";
import { settingsIpc, type FolderRule, type FolderTree } from "../ipc";
import { addablePages, cleanFolderName, EMPTY_RULE, flatFolders, folderArg, foldersError, folderTitle, ruleFields, unsortedText, type RuleFields } from "../settingsLogic";

export function FoldersPanel() {
  const [tree, setTree] = useState<FolderTree | null>(null);
  const [sel, setSel] = useState<number | null>(null);
  const [name, setName] = useState("");
  const [rule, setRule] = useState<RuleFields>(EMPTY_RULE);
  const [add, setAdd] = useState("");
  const { err, busy, run } = useAction();
  const load = async () => {
    const t = await settingsIpc.foldersTree();
    setTree(t);
    return t;
  };
  useEffect(() => {
    void run(async () => void (await load()));
  }, []);
  const rows = tree ? flatFolders(tree.roots) : [];
  const cur = rows.find((r) => r.n.id === sel)?.n ?? null;
  // rule of the chosen smart folder into the fields
  useEffect(() => {
    const r: FolderRule | null = cur?.rule ?? null;
    if (r) setRule(ruleFields(r));
  }, [sel, cur?.rule_text]);
  const op = (arg: string, after?: (t: FolderTree) => void) =>
    run(async () => {
      const r = await execKernel("proj.folders", arg);
      if (!r.ok) throw new Error(r.message);
      const t = await load();
      after?.(t);
    });
  const clean = cleanFolderName(name);
  const show = (num: number) => {
    closePanel();
    view.sheet?.scrollToPage(num);
  };
  return (
    <Win
      title="Ordner der Blätter"
      width={680}
      height={470}
      hint="Eigener Baum über den Blättern; ein Blatt darf in mehreren Ordnern liegen."
      error={err || foldersError(tree)}
      onClose={closePanel}
      footer={<Btn onClick={closePanel}>Schliessen</Btn>}
    >
      {!tree ? (
        <Note>Wird geladen …</Note>
      ) : !tree.available ? (
        <Btn disabled={busy} onClick={() => void run(async () => void (await load()))}>Erneut laden</Btn>
      ) : (
        <div style={{ display: "grid", gridTemplateColumns: "230px 1fr", gap: 12, padding: "0 var(--form-pad)", minHeight: 0 }}>
          <div style={{ display: "grid", gap: 6, alignContent: "start" }}>
            <div role="tree" aria-label="Ordner" style={{ border: "1px solid var(--line)", borderRadius: 2, height: 250, overflow: "auto" }}>
              {rows.length === 0 && <div className="sg-muted" style={{ padding: 8 }}>Noch keine Ordner.</div>}
              {rows.map(({ n, depth }) => (
                <div key={n.id} role="treeitem" aria-selected={n.id === sel} className={`sg-mi${n.id === sel ? " is-hover" : ""}`} style={{ gridTemplateColumns: "1fr auto", padding: `3px 8px 3px ${8 + depth * 14}px`, cursor: "pointer" }} onClick={() => { setSel(n.id); setName(n.name); }}>
                  <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontWeight: n.smart ? 400 : 600, fontStyle: n.smart ? "italic" : undefined }}>{n.name}</span>
                  <span className="sg-muted" style={{ fontSize: 11 }}>{n.pages.length}</span>
                </div>
              ))}
            </div>
            <input className="sg-input" value={name} placeholder="Name" onChange={(e) => setName(e.target.value)} aria-label="Name des Ordners" />
            <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
              <Btn disabled={busy || !clean} onClick={() => void op(folderArg.create(clean), (t) => setSel(flatFolders(t.roots).at(-1)?.n.id ?? null))}>Neu</Btn>
              <Btn disabled={busy || !clean || sel === null} onClick={() => void op(folderArg.create(clean, sel!))}>Unterordner</Btn>
              <Btn disabled={busy || !clean || sel === null || clean === cur?.name} onClick={() => void op(folderArg.rename(sel!, clean))}>Umbenennen</Btn>
              <Btn danger disabled={busy || sel === null} onClick={() => void op(folderArg.remove(sel!), () => setSel(null))}>Löschen</Btn>
            </div>
            {rows.length === 0 && <Btn disabled={busy} onClick={() => void op(folderArg.standard)}>Standardordner anlegen</Btn>}
            {tree.missing > 0 && <Btn disabled={busy} onClick={() => void op(folderArg.cleanup)}>{tree.missing} fehlende Einträge entfernen</Btn>}
          </div>
          <div style={{ display: "grid", gap: 6, alignContent: "start", minWidth: 0 }}>
            {!cur ? (
              <>
                <Note>Ordner wählen, oder links einen Namen eintippen und „Neu“ wählen.</Note>
                <Section>Intelligenter Ordner</Section>
                <RuleInputs rule={rule} setRule={setRule} />
                <div><Btn disabled={busy || !clean} onClick={() => void op(folderArg.smart(clean, rule))}>Intelligenten Ordner anlegen</Btn></div>
              </>
            ) : (
              <>
                <div className="sg-muted" style={{ fontWeight: 600 }}>{folderTitle(cur)}</div>
                {cur.smart && (
                  <>
                    <RuleInputs rule={rule} setRule={setRule} />
                    <div><Btn disabled={busy} onClick={() => void op(folderArg.rule(cur.id, rule))}>Regel ändern</Btn></div>
                  </>
                )}
                <div role="list" aria-label="Blätter des Ordners" style={{ border: "1px solid var(--line)", borderRadius: 2, height: cur.smart ? 120 : 190, overflow: "auto" }}>
                  {cur.pages.length === 0 && <div className="sg-muted" style={{ padding: 8 }}>{cur.smart ? "Kein Blatt passt zur Regel." : "Noch kein Blatt in diesem Ordner."}</div>}
                  {cur.pages.map((p) => (
                    <div key={p.num} role="listitem" className="sg-mi" style={{ gridTemplateColumns: "1fr auto auto", padding: "3px 8px", opacity: p.missing ? 0.55 : 1 }}>
                      <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{p.missing ? "(fehlt) " : ""}Blatt {p.num}, {p.title}</span>
                      <Btn disabled={p.missing} onClick={() => show(p.num)}>Zeigen</Btn>
                      {!cur.smart && <Btn onClick={() => void op(folderArg.removePage(cur.id, p.num))}>Entfernen</Btn>}
                    </div>
                  ))}
                </div>
                {!cur.smart && (
                  <div style={{ display: "flex", gap: 6 }}>
                    <select className="sg-input" value={add} aria-label="Blatt hinzufügen" onChange={(e) => setAdd(e.target.value)}>
                      <option value="">Blatt hinzufügen …</option>
                      {addablePages(tree, cur).map((p) => <option key={p.num} value={p.num}>{`Blatt ${p.num}, ${p.title}`}</option>)}
                    </select>
                    <Btn disabled={busy || !add} onClick={() => void op(folderArg.addPage(cur.id, add), () => setAdd(""))}>Ablegen</Btn>
                  </div>
                )}
              </>
            )}
            <div className="sg-muted" style={{ fontSize: 11 }}>{unsortedText(tree)}</div>
          </div>
        </div>
      )}
    </Win>
  );
}

function RuleInputs({ rule, setRule }: { rule: RuleFields; setRule: (r: RuleFields) => void }) {
  const f = (k: keyof typeof rule, label: string, w?: number) => (
    <label style={{ display: "grid", gap: 2, fontSize: 11, color: "var(--ink-muted)" }}>
      {label}
      <input className="sg-input sg-mono" style={w ? { width: w } : undefined} value={rule[k]} onChange={(e) => setRule({ ...rule, [k]: e.target.value })} aria-label={label} />
    </label>
  );
  return (
    <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
      {f("anl", "Anlage", 80)}
      {f("ort", "Ort", 80)}
      {f("from", "Blatt von", 70)}
      {f("to", "bis", 70)}
      {f("text", "Wort im Titel", 120)}
    </div>
  );
}
