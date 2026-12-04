// Blattverwaltung: neues Blatt, verschieben, entfernen, aus anderem Schema einsetzen, neues Projekt.
// Jeder Dialog hat eine Hauptaktion; Fehler des Kerns stehen im Dialog, nichts ändert sich dann.

import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState, type ReactNode } from "react";
import { applyPages, clearUnsaved, guardUnsaved, showWorkspace, unsavedAction } from "../commands/open";
import { execKernel } from "../commands/registry";
import { core, type FormInfo } from "../ipc";
import { store, useUi } from "../state";
import { NewSheet, SaveTemplate } from "./TemplateDialogs";

export function Modal({ title, hint, children, action, actionLabel, danger, disabled, error, onClose, extra }: { extra?: { label: string; danger?: boolean; onClick: () => void }; title: string; hint?: string; children: ReactNode; action: () => void; actionLabel: string; danger?: boolean; disabled?: boolean; error: string; onClose: () => void }) {
  return (
    <div style={{ position: "fixed", inset: 0, background: "var(--scrim, rgba(0,0,0,.45))", display: "grid", placeItems: "center", zIndex: 50 }} onMouseDown={onClose}>
      <div
        className="sg-pop"
        role="dialog"
        aria-label={title}
        style={{ width: 460, padding: 0 }}
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape") onClose();
          else if (e.key === "Enter" && !disabled && (e.target as HTMLElement).tagName !== "BUTTON") action();
        }}
      >
        <div className="sg-ins-head"><b>{title}</b></div>
        <div className="sg-dlg-body">{children}</div>
        {hint && <div className="sg-dlg-hint">{hint}</div>}
        {error && <div className="sg-dlg-err">{error}</div>}
        <div className="sg-dlg-foot">
          {extra && <button type="button" className="sg-btn sg-btn--secondary" style={extra.danger ? { color: "var(--danger)", borderColor: "var(--danger)", marginRight: "auto" } : { marginRight: "auto" }} onClick={extra.onClick}>{extra.label}</button>}
          <button type="button" className="sg-btn sg-btn--secondary" onClick={onClose}>Abbrechen</button>
          <button type="button" className={`sg-btn ${danger ? "sg-btn--secondary" : "sg-btn--primary"}`} style={danger ? { color: "var(--danger)", borderColor: "var(--danger)" } : undefined} disabled={disabled} onClick={action}>{actionLabel}</button>
        </div>
      </div>
    </div>
  );
}

export const Row = ({ label, children }: { label: string; children: ReactNode }) => (
  <div className="sg-field">
    <label>{label}</label>
    {children}
  </div>
);

function FormSelect({ forms, value, onChange }: { forms: FormInfo[]; value: string; onChange: (v: string) => void }) {
  return (
    <select className="sg-input" value={value} onChange={(e) => onChange(e.target.value)} aria-label="Formular">
      {forms.length === 0 && <option value="">Keine Formulare gefunden</option>}
      {forms.map((f) => (
        <option key={f.path} value={f.path}>{f.name}</option>
      ))}
    </select>
  );
}

export const close = () => store.set({ dialog: "" });
const num = (s: string) => (/^\d+$/.test(s.trim()) ? parseInt(s, 10) : NaN);
const base = (p: string) => p.split(/[\\/]/).slice(-2).join("\\") || "Nicht gewählt";

/** Pfadanzeige mit Wählen-Knopf. */
export function PathPick({ value, onPick }: { value: string; onPick: () => void }) {
  return (
    <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
      <span className="sg-input" style={{ flex: 1, overflow: "hidden", whiteSpace: "nowrap", textOverflow: "ellipsis", display: "block", lineHeight: "26px" }} title={value}>{base(value)}</span>
      <button type="button" className="sg-btn sg-btn--secondary" onClick={onPick}>Wählen …</button>
    </div>
  );
}

function MovePage() {
  const from = useUi((s) => s.dialogPage);
  const [to, setTo] = useState(String(from));
  const [err, setErr] = useState("");
  const go = async () => {
    try {
      const r = await core.pageMove(from, num(to));
      applyPages(r.info, num(to), r.message);
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal title={`Blatt ${from} verschieben`} hint="Verweise, Lage-Angaben und Formularfelder werden angepasst." action={() => void go()} actionLabel="Verschieben" disabled={isNaN(num(to)) || num(to) === from} error={err} onClose={close}>
      <Row label="Neue Nummer"><input className="sg-input sg-mono" autoFocus value={to} onChange={(e) => setTo(e.target.value)} aria-label="Neue Nummer" /></Row>
    </Modal>
  );
}

/** „3, 140-142“ → [3, 140, 141, 142]; ungültig → null. */
export function parsePages(s: string): number[] | null {
  const out: number[] = [];
  for (const part of s.split(/[,;\s]+/).filter(Boolean)) {
    const m = /^(\d+)(?:\s*[-–]\s*(\d+))?$/.exec(part);
    if (!m) return null;
    const a = Number(m[1]);
    const b = m[2] ? Number(m[2]) : a;
    if (b < a || b - a > 500) return null;
    for (let i = a; i <= b; i++) out.push(i);
  }
  return out.length ? [...new Set(out)] : null;
}

function RemovePage() {
  const n = useUi((s) => s.dialogPage);
  const pages = useUi((s) => s.pages);
  const proposal = useUi((s) => s.ai?.proposal ?? null);
  const [spec, setSpec] = useState(String(n));
  const [err, setErr] = useState("");
  const list = parsePages(spec);
  const known = list?.filter((x) => pages.some((p) => p.num === x)) ?? [];
  const missing = list?.filter((x) => !pages.some((p) => p.num === x)) ?? [];
  const go = async () => {
    if (!known.length) return;
    try {
      const r = await core.pagesRemove(known);
      const next = r.info.pages.find((p) => p.num > known[0])?.num ?? r.info.pages[r.info.pages.length - 1]?.num ?? 0;
      applyPages(r.info, next, r.message);
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  const discard = async () => {
    try {
      await core.aiDecide(false);
      setErr("");
    } catch (e) {
      setErr(String(e));
    }
  };
  const one = known.length === 1 ? pages.find((p) => p.num === known[0]) : undefined;
  return (
    <Modal
      title="Blätter entfernen"
      hint="Verweise von und zu diesen Blättern werden gelöscht. Strg+Z holt sie zurück."
      action={() => void go()}
      actionLabel={known.length > 1 ? `${known.length} Blätter entfernen` : "Entfernen"}
      danger
      disabled={!known.length || !!proposal}
      error={proposal ? "Ein Vorschlag der KI ist offen: erst übernehmen oder verwerfen." : err}
      extra={proposal ? { label: "Vorschlag verwerfen", onClick: () => void discard() } : undefined}
      onClose={close}
    >
      <Row label="Blätter"><input className="sg-input sg-mono" autoFocus value={spec} onChange={(e) => setSpec(e.target.value)} aria-label="Blätter, z. B. 3, 140-142" placeholder="3, 140-142" /></Row>
      <div style={{ padding: "0 var(--form-pad)", minHeight: 18 }} className="sg-muted">
        {list === null ? "Nummern mit Komma, Bereiche mit Bindestrich" : one ? `${one.num} ${one.title}` : `${known.length} Blätter${missing.length ? `, ${missing.join(", ")} gibt es nicht` : ""}`}
      </div>
    </Modal>
  );
}

function InsertPage() {
  const [src, setSrc] = useState("");
  const [list, setList] = useState<[number, string][]>([]);
  const [srcNum, setSrcNum] = useState(0);
  const [n, setN] = useState("");
  const [title, setTitle] = useState("");
  const [err, setErr] = useState("");
  useEffect(() => {
    void core.pageDefaults().then(([, next]) => setN(String(next)));
  }, []);
  const pick = async () => {
    const p = await open({ directory: true, multiple: false, title: "Schema wählen (Ordner .ewf)" });
    if (!p || Array.isArray(p)) return;
    try {
      const pages = await core.pagesOf(p);
      setSrc(p);
      setList(pages);
      setSrcNum(pages[0]?.[0] ?? 0);
      setTitle(pages[0]?.[1] ?? "");
      setErr("");
    } catch (e) {
      setErr(String(e));
    }
  };
  const go = async () => {
    try {
      const r = await core.pageInsert(num(n), src, srcNum, title);
      applyPages(r.info, num(n), r.message);
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal title="Blatt einsetzen" hint="Das Blatt wird mit seinen Geräten übernommen." action={() => void go()} actionLabel="Einsetzen" disabled={isNaN(num(n)) || !src || !srcNum} error={err} onClose={close}>
      <Row label="Schema"><PathPick value={src} onPick={() => void pick()} /></Row>
      {list.length > 0 && (
        <Row label="Blatt">
          <select
            className="sg-input"
            value={srcNum}
            aria-label="Quellblatt"
            onChange={(e) => {
              const v = parseInt(e.target.value, 10);
              setSrcNum(v);
              setTitle(list.find((p) => p[0] === v)?.[1] ?? "");
            }}
          >
            {list.map(([k, t]) => (
              <option key={k} value={k}>{k}  {t}</option>
            ))}
          </select>
        </Row>
      )}
      <Row label="Neue Nummer"><input className="sg-input sg-mono" value={n} onChange={(e) => setN(e.target.value)} aria-label="Neue Nummer" /></Row>
      <Row label="Titel"><input className="sg-input" value={title} onChange={(e) => setTitle(e.target.value)} aria-label="Titel" /></Row>
    </Modal>
  );
}

function NewProject() {
  const [forms, setForms] = useState<FormInfo[]>([]);
  const [name, setName] = useState("");
  const [folder, setFolder] = useState("");
  const [template, setTemplate] = useState("");
  const [form, setForm] = useState("");
  const [title, setTitle] = useState("Deckblatt");
  const [err, setErr] = useState("");
  useEffect(() => {
    void core.pageDefaults().then(([f]) => {
      setForms(f);
      setForm(f[0]?.path ?? "");
    });
    // das geöffnete Schema ist die naheliegende Vorlage
    void core.workspace().then((w) => w.path && setTemplate(w.path));
  }, []);
  const pickDir = async (set: (v: string) => void, t: string) => {
    const p = await open({ directory: true, multiple: false, title: t });
    if (p && !Array.isArray(p)) set(p);
  };
  const go = async () => {
    try {
      if (store.get().dirty) {
        // Ungespeichertes: erst fragen, der Dialog „Neues Projekt“ schliesst sich
        close();
        guardUnsaved(async (discard) => {
          try {
            showWorkspace(await core.newProject(name, folder, template, form, title, discard));
          } catch (e) {
            store.set({ message: String(e) });
          }
        });
        return;
      }
      showWorkspace(await core.newProject(name, folder, template, form, title));
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal title="Neues Projekt" hint="Übernimmt Kopfdaten, Logo und Einstellungen aus der Vorlage." action={() => void go()} actionLabel="Erstellen" disabled={!name.trim() || !folder || !template || !form} error={err} onClose={close}>
      <Row label="Name"><input className="sg-input" autoFocus value={name} placeholder="z. B. Heizung_Nord" onChange={(e) => setName(e.target.value)} aria-label="Name" /></Row>
      <Row label="Speicherort"><PathPick value={folder} onPick={() => void pickDir(setFolder, "Ordner für das neue Projekt")} /></Row>
      <Row label="Vorlage"><PathPick value={template} onPick={() => void pickDir(setTemplate, "Bestehendes .ewf-Projekt als Vorlage")} /></Row>
      <Row label="Formular"><FormSelect forms={forms} value={form} onChange={setForm} /></Row>
      <Row label="Titel"><input className="sg-input" value={title} onChange={(e) => setTitle(e.target.value)} aria-label="Titel" /></Row>
    </Modal>
  );
}

function NewText() {
  const [text, setText] = useState("");
  const [size, setSize] = useState("12");
  const sz = parseFloat(size.replace(",", "."));
  const bad = !text.trim() || !(sz >= 4 && sz <= 72);
  const go = async () => {
    await execKernel("tool.text.commit", `${sz}
${text}`);
    close();
  };
  return (
    <Modal title="Neuer Text" hint="Umschalt+Enter: neue Zeile" action={() => void go()} actionLabel="Einfügen" disabled={bad} error="" onClose={close}>
      <Row label="Text">
        <textarea
          className="sg-input"
          autoFocus
          rows={3}
          style={{ height: "auto", resize: "none", padding: "4px 8px" }}
          value={text}
          aria-label="Text"
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && e.shiftKey) e.stopPropagation();
          }}
        />
      </Row>
      <Row label="Grösse (pt)"><input className="sg-input sg-mono" value={size} onChange={(e) => setSize(e.target.value)} aria-label="Grösse" /></Row>
    </Modal>
  );
}

function EditText() {
  const e = useUi((s) => s.editText);
  const [text, setText] = useState(e?.text ?? "");
  const [err, setErr] = useState("");
  const go = async () => {
    if (!e) return;
    const r = await execKernel("text.set", `${e.idx}
${text}`);
    if (!r.ok) {
      setErr(r.message);
      return;
    }
    close();
  };
  return (
    <Modal title="Text ändern" hint="Mehrere Zeilen sind möglich; Umschalt+Enter macht eine neue Zeile." action={() => void go()} actionLabel="Übernehmen" disabled={!text.trim() || text === e?.text} error={err} onClose={close}>
      <Row label="Text">
        <textarea
          className="sg-input"
          autoFocus
          rows={3}
          style={{ height: "auto", resize: "none", padding: "4px 8px" }}
          value={text}
          aria-label="Text"
          onFocus={(ev) => ev.currentTarget.select()}
          onChange={(ev) => setText(ev.target.value)}
          onKeyDown={(ev) => {
            if (ev.key === "Enter" && ev.shiftKey) ev.stopPropagation();
          }}
        />
      </Row>
    </Modal>
  );
}

function FormDialog() {
  const spec = useUi((s) => s.form);
  const [vals, setVals] = useState<Record<string, string>>(() => Object.fromEntries((spec?.fields ?? []).map((f) => [f.key, f.value])));
  const [opts, setOpts] = useState<Record<string, string[]>>({});
  const [err, setErr] = useState("");
  useEffect(() => {
    for (const f of spec?.fields ?? []) {
      if (f.choices) void core.choices(f.choices).then((v) => setOpts((o) => ({ ...o, [f.key]: v.map((c) => c.arg) })));
    }
  }, [spec]);
  if (!spec) return null;
  const go = async () => {
    const parts: string[] = [];
    for (const f of spec.fields) {
      const v = (vals[f.key] ?? "").trim();
      if (f.kind === "check") {
        if (v === "ja") parts.push(`${f.key}=ja`);
      } else if (v) parts.push(f.bare ? v : `${f.key}=${v.replace(/;/g, ",")}`);
    }
    const r = await execKernel(spec.cmd, parts.join(";"));
    if (!r.ok) return setErr(r.message);
    close();
  };
  return (
    <Modal title={spec.title} hint={spec.hint} action={() => void go()} actionLabel={spec.action} error={err} onClose={close}>
      {spec.fields.map((f) => (
        <Row key={f.key} label={f.label}>
          {f.kind === "check" ? (
            <input type="checkbox" checked={vals[f.key] === "ja"} onChange={(e) => setVals({ ...vals, [f.key]: e.target.checked ? "ja" : "" })} aria-label={f.label} />
          ) : f.kind === "select" ? (
            <select className="sg-input" value={vals[f.key] ?? ""} onChange={(e) => setVals({ ...vals, [f.key]: e.target.value })} aria-label={f.label}>
              {!f.options && <option value="">alle</option>}
              {(f.options ?? opts[f.key] ?? []).map((o) => (
                <option key={o} value={o}>{o}</option>
              ))}
            </select>
          ) : (
            <input className="sg-input" type={f.kind === "number" ? "number" : "text"} value={vals[f.key] ?? ""} onChange={(e) => setVals({ ...vals, [f.key]: e.target.value })} aria-label={f.label} />
          )}
        </Row>
      ))}
    </Modal>
  );
}

function Choose() {
  const ch = useUi((s) => s.choice);
  const [q, setQ] = useState("");
  const [items, setItems] = useState<{ arg: string; label: string; hint: string }[]>([]);
  const [err, setErr] = useState("");
  useEffect(() => {
    if (!ch) return;
    let alive = true;
    void core.choices(ch.kind, q).then((v) => alive && setItems(v)).catch((e) => setErr(String(e)));
    return () => {
      alive = false;
    };
  }, [ch, q]);
  if (!ch) return null;
  const pick = async (arg: string) => {
    const r = await execKernel(ch.cmd, arg);
    if (!r.ok) return setErr(r.message);
    close();
  };
  return (
    <Modal title={ch.title} action={() => items[0] && void pick(items[0].arg)} actionLabel="Wählen" disabled={!items.length} error={err} onClose={close}>
      {ch.search && <Row label="Suche"><input className="sg-input" autoFocus value={q} onChange={(e) => setQ(e.target.value)} aria-label="Suche" /></Row>}
      <div style={{ maxHeight: 320, overflow: "auto" }}>
        {items.length === 0 && <div className="sg-muted" style={{ padding: "6px var(--form-pad)" }}>Keine Einträge.</div>}
        {items.map((it) => (
          <button key={it.arg} type="button" className="sg-mi" style={{ width: "100%", textAlign: "left", font: "inherit", color: "inherit", background: "transparent", border: 0 }} onClick={() => void pick(it.arg)}>
            {/* .sg-mi: Spalte 1 ist die Symbolspalte (20 px); Name und Hinweis gehören zusammen in die breite Spalte */}
            <span aria-hidden="true" />
            <span>
              {it.label}
              {it.hint && <small>{it.hint}</small>}
            </span>
          </button>
        ))}
      </div>
    </Modal>
  );
}

function Unsaved() {
  const name = useUi((s) => s.docName);
  const [err, setErr] = useState("");
  const run = async (discard: boolean) => {
    const f = unsavedAction();
    if (!f) return close();
    if (!discard) {
      const r = await execKernel("file.save");
      if (!r.ok) return setErr(r.message);
    }
    clearUnsaved();
    close();
    await f(discard);
  };
  return (
    <Modal title="Ungespeicherte Änderungen" hint={`In „${name}“ gibt es Änderungen, die noch nicht gespeichert sind.`} action={() => void run(false)} actionLabel="Speichern und weiter" error={err} onClose={() => { clearUnsaved(); close(); }} extra={{ label: "Verwerfen", danger: true, onClick: () => void run(true) }}>
      <div style={{ padding: "0 var(--form-pad)" }}>Soll vor dem Wechsel gespeichert werden? Beim Speichern entsteht einmalig eine Sicherungskopie des Originals.</div>
    </Modal>
  );
}

export function PageDialogs() {
  const d = useUi((s) => s.dialog);
  switch (d) {
    case "page-new": return <NewSheet />;
    case "template-save": return <SaveTemplate />;
    case "page-move": return <MovePage />;
    case "page-remove": return <RemovePage />;
    case "page-insert": return <InsertPage />;
    case "project-new": return <NewProject />;
    case "text-new": return <NewText />;
    case "text-edit": return <EditText />;
    case "unsaved": return <Unsaved />;
    case "choose": return <Choose />;
    case "form": return <FormDialog />;
    default: return null;
  }
}
