// The company standard in the settings window: its version and change log with export, import and the assistant for a new
// company (company scope), and which version the open project follows with the offer to take a newer one (project scope).
// Every list has a fixed height, so nothing moves when a version is chosen or a notice comes.

import { open, save } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { changeSettings } from "../commands/settings";
import { afterChange, Btn, Section } from "../project/projectUi";
import { store } from "../state";
import { Seg } from "./controls";
import { settingsIpc, type SettingDef, type StandardDiff, type StandardOverview, type StandardStatus } from "./ipc";
import {
  authorLine,
  changeLines,
  COLOURS,
  createdLine,
  diffRows,
  emptySetup,
  followActions,
  followLine,
  LETTERS,
  logRows,
  overviewLine,
  PAPERS,
  setupPatch,
  setupProblem,
  setupSpec,
  suggestedDir,
  touchedCount,
  UPDATE_ACTIONS,
  updateDetail,
  updateHeadline,
  type SetupForm,
} from "./standardLogic";
import { stepIndex } from "./windowLogic";

const message = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/** A dialog box over the window: fixed size, Escape closes. */
function Box({ label, wide, children, onCancel }: { label: string; wide?: boolean; children: ReactNode; onCancel: () => void }) {
  return (
    <div className="st-fx-scrim">
      <div className={`st-fx${wide ? " is-wide" : ""}`} role="alertdialog" aria-label={label} onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), onCancel())}>
        {children}
      </div>
    </div>
  );
}

// ---------------------------------------------------------------- company scope

export function CompanyStandardBlock({ defs, reload }: { defs: readonly SettingDef[]; reload: () => void }) {
  const [o, setO] = useState<StandardOverview | null>(null);
  const [sel, setSel] = useState(0);
  const [line, setLine] = useState("");
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const [setup, setSetup] = useState(false);

  const read = useCallback(async () => {
    try {
      setO(await settingsIpc.standardOverview());
    } catch (e) {
      setErr(message(e));
    }
  }, []);
  useEffect(() => {
    void read();
  }, [read, defs]);

  const act = async (f: () => Promise<string>) => {
    setBusy(true);
    setErr("");
    setLine("");
    try {
      setLine(await f());
    } catch (e) {
      setErr(message(e));
    } finally {
      setBusy(false);
    }
    await read();
    reload();
  };
  const exportIt = () =>
    act(async () => {
      const path = await save({ title: "Firmenstandard ausgeben", defaultPath: `${o?.name || "Firmenstandard"}.kxstd`, filters: [{ name: "Firmenstandard", extensions: ["kxstd"] }] });
      if (!path) return "";
      const m = await settingsIpc.standardExport(path);
      return `Version ${m.standard_version} mit ${m.files.length} Dateien ausgegeben`;
    });
  const importIt = () =>
    act(async () => {
      const path = await open({ multiple: false, title: "Firmenstandard einlesen", filters: [{ name: "Firmenstandard", extensions: ["kxstd"] }] });
      if (!path || Array.isArray(path)) return "";
      const r = await settingsIpc.standardImport(path);
      return `Als Version ${r.version} eingelesen: ${r.files} Dateien, ${r.changes} Änderungen`;
    });

  const rows = o ? logRows(o.log) : [];
  const cur = Math.min(sel, Math.max(0, rows.length - 1));
  const lines = o ? changeLines(o.log[cur], defs) : [];
  const key = (e: KeyboardEvent) => {
    const next = stepIndex(cur, e.key, rows.length);
    if (next !== null) (e.preventDefault(), setSel(next));
  };
  const manager = o?.manager ?? false;
  return (
    <>
      <Section>Firmenstandard</Section>
      <div className="st-std">
        <div className="st-std-line" title={o?.dir}>
          {o ? overviewLine(o) : "Lädt …"}
        </div>
        <div className="st-std-acts">
          <Btn onClick={() => void exportIt()} disabled={busy || !o?.exists} title="Den ganzen Standard als eine Datei ausgeben">
            Ausgeben …
          </Btn>
          <Btn onClick={() => void importIt()} disabled={busy || !manager} title={manager ? "Einen ausgegebenen Standard als neue Version einlesen" : "Nur, wer den Firmenstandard pflegt"}>
            Einlesen …
          </Btn>
          <Btn onClick={() => setSetup(true)} disabled={busy}>
            Neue Firma einrichten …
          </Btn>
        </div>
        <div className="st-std-log" role="listbox" tabIndex={0} aria-label="Änderungsprotokoll" aria-activedescendant={rows[cur] ? `st-log-${rows[cur].version}` : undefined} onKeyDown={key}>
          {rows.map((r, i) => (
            <div key={r.version} id={`st-log-${r.version}`} role="option" aria-selected={i === cur} className={`st-std-row${i === cur ? " is-cur" : ""}`} onClick={() => setSel(i)}>
              <span className="st-std-ver">{r.title}</span>
              <span className="st-std-who" title={r.who}>
                {r.who}
              </span>
              <span className="st-std-date">{r.date}</span>
              <span className="st-std-note" title={r.note}>
                {r.note}
              </span>
            </div>
          ))}
        </div>
        <div className="st-std-changes" role="list" aria-label="Änderungen der Version">
          {lines.map((l, i) => (
            <div key={i} role="listitem" className="st-std-change" title={l}>
              {l}
            </div>
          ))}
        </div>
        <div className={`st-std-msg${err ? " is-error" : ""}`} role={err ? "alert" : undefined} title={err || line || (o ? authorLine(o) : "")}>
          {err || line || (o ? authorLine(o) : "")}
        </div>
      </div>
      {setup && (
        <SetupDialog
          manager={o?.author === "unbekannt" ? "" : (o?.author ?? "")}
          onCancel={() => setSetup(false)}
          onDone={(text) => {
            setSetup(false);
            store.set({ message: text });
            setLine(text);
            void read();
            reload();
          }}
        />
      )}
    </>
  );
}

// ---------------------------------------------------------------- project scope

export function ProjectStandardBlock({ status, reload }: { status: StandardStatus | null; reload: () => void }) {
  const [diff, setDiff] = useState<StandardDiff | null>(null);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const s = status;
  const acts = s ? followActions(s) : { review: false, keep: false, hold: false };

  const look = async () => {
    setErr("");
    try {
      setDiff(await settingsIpc.standardDiff());
    } catch (e) {
      setErr(message(e));
    }
  };
  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    setErr("");
    try {
      await f();
    } catch (e) {
      setErr(message(e));
    } finally {
      setBusy(false);
    }
    reload();
  };
  const keep = () =>
    run(async () => {
      const r = await settingsIpc.standardDecline();
      if (!r.ok) throw new Error(r.message);
      await afterChange(r);
    });
  const take = (existing: "follow" | "keep") =>
    run(async () => {
      const r = await settingsIpc.standardUpdate(existing);
      if (!r.ok) throw new Error(r.message);
      setDiff(null);
      await afterChange(r);
    });
  return (
    <>
      <Section>Firmenstandard des Projekts</Section>
      <div className="st-std">
        <div className={`st-std-line${s?.offered ? " is-offer" : ""}`} title={s ? followLine(s) : ""}>
          {s ? followLine(s) : "Lädt …"}
        </div>
        <div className="st-std-acts">
          <Btn primary={acts.review} onClick={() => void look()} disabled={busy || !acts.review} title="Zeigt, was sich im Projekt ändern würde">
            Unterschiede …
          </Btn>
          <Btn onClick={() => void keep()} disabled={busy || !acts.keep} title="Das Projekt bleibt bei seiner Version, die neuere wird nicht mehr angeboten">
            Version behalten
          </Btn>
          <Btn onClick={() => void take("keep")} disabled={busy || !acts.hold} title="Das Projekt hält den heutigen Stand der Firma fest und folgt ab jetzt dieser Version">
            Version festhalten
          </Btn>
        </div>
        <div className={`st-std-msg${err ? " is-error" : ""}`} role={err ? "alert" : undefined} title={err}>
          {err}
        </div>
      </div>
      {diff && <UpdateDialog diff={diff} busy={busy} error={err} onTake={(x) => void take(x)} onKeep={() => (setDiff(null), void keep())} onCancel={() => setDiff(null)} />}
    </>
  );
}

function UpdateDialog({ diff, busy, error, onTake, onKeep, onCancel }: { diff: StandardDiff; busy: boolean; error: string; onTake: (existing: "follow" | "keep") => void; onKeep: () => void; onCancel: () => void }) {
  const rows = diffRows(diff.items);
  const touched = touchedCount(diff.items) > 0;
  const detail = updateDetail(diff.items);
  return (
    <Box label="Firmenstandard übernehmen" wide onCancel={onCancel}>
      <div className="st-fx-head">Firmenstandard {diff.status.version}</div>
      <div className="st-fx-line" title={updateHeadline(diff.status, rows.length)}>
        {updateHeadline(diff.status, rows.length)}
      </div>
      <div className="st-fx-sheets" title={detail}>
        {detail}
      </div>
      <div className="st-fx-list" role="list" aria-label="Unterschiede">
        {rows.map((r) => (
          <div key={r.key} role="listitem" className="st-fx-row" title={`${r.label}: ${r.text}`}>
            <span className="st-fx-text">
              {r.label}: {r.text}
            </span>
            <span className="st-fx-sheet">{r.flag}</span>
          </div>
        ))}
      </div>
      <div className={`st-fx-more${error ? " is-error" : ""}`} role={error ? "alert" : undefined} title={error || undefined}>
        {error}
      </div>
      <div className="st-fx-foot">
        <Btn onClick={onCancel} disabled={busy}>
          Abbrechen
        </Btn>
        <Btn onClick={onKeep} disabled={busy} title="Das Projekt bleibt bei seiner Version">
          Version behalten
        </Btn>
        {touched ? (
          <>
            <Btn onClick={() => onTake(UPDATE_ACTIONS[0].existing)} disabled={busy} title={UPDATE_ACTIONS[0].title}>
              {UPDATE_ACTIONS[0].label}
            </Btn>
            <button type="button" className="sg-btn sg-btn--primary" autoFocus disabled={busy} title={UPDATE_ACTIONS[1].title} onClick={() => onTake(UPDATE_ACTIONS[1].existing)}>
              {UPDATE_ACTIONS[1].label}
            </button>
          </>
        ) : (
          <button type="button" className="sg-btn sg-btn--primary" autoFocus disabled={busy} title="Ein Schritt zum Rückgängigmachen" onClick={() => onTake("follow")}>
            Übernehmen
          </button>
        )}
      </div>
    </Box>
  );
}

// ---------------------------------------------------------------- the assistant

function SetupDialog({ manager, onDone, onCancel }: { manager: string; onDone: (text: string) => void; onCancel: () => void }) {
  const [f, setF] = useState<SetupForm>(() => emptySetup(manager));
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const first = useRef<HTMLInputElement>(null);
  useEffect(() => first.current?.focus(), []);
  const set = (patch: Partial<SetupForm>) => (setF((x) => ({ ...x, ...patch })), setErr(""));
  const problem = setupProblem(f);
  const pickDir = async () => {
    const p = await open({ directory: true, multiple: false, title: "Ordner der Firma wählen" });
    if (p && !Array.isArray(p)) set({ dir: suggestedDir(p, f.name) });
  };
  const pickLogo = async () => {
    const p = await open({ multiple: false, title: "Logo wählen", filters: [{ name: "Bild", extensions: ["png"] }] });
    if (p && !Array.isArray(p)) set({ logo: p });
  };
  const go = async () => {
    if (problem || busy) return;
    setBusy(true);
    try {
      const created = await settingsIpc.companySetup(setupSpec(f));
      await changeSettings(setupPatch(f, created));
      onDone(createdLine(created));
    } catch (e) {
      setErr(message(e));
    } finally {
      setBusy(false);
    }
  };
  const enter = (e: KeyboardEvent) => {
    if (e.key === "Enter" && e.target instanceof HTMLInputElement) (e.preventDefault(), void go());
  };
  const text = (id: keyof SetupForm, label: string, extra?: ReactNode, ref?: React.Ref<HTMLInputElement>) => (
    <div className="st-su-row">
      <label htmlFor={`st-su-${id}`}>{label}</label>
      <div className="st-su-ctl">
        <input id={`st-su-${id}`} ref={ref} className="sg-input" value={f[id]} onChange={(e) => set({ [id]: e.target.value })} />
        {extra}
      </div>
    </div>
  );
  return (
    <div className="st-fx-scrim">
      <div className="st-su" role="dialog" aria-label="Neue Firma einrichten" onKeyDown={(e) => (e.key === "Escape" ? (e.stopPropagation(), onCancel()) : enter(e))}>
        <div className="st-fx-head">Neue Firma einrichten</div>
        {text("name", "Firmenname", undefined, first)}
        {text("address", "Adresse")}
        {text(
          "logo",
          "Logo",
          <Btn onClick={() => void pickLogo()} disabled={busy}>
            Wählen …
          </Btn>,
        )}
        {text("manager", "Pflege durch")}
        <div className="st-su-row">
          <label>Kennzeichnung</label>
          <div className="st-su-ctl">
            <Seg value={f.letters} options={LETTERS.map((x) => ({ value: x.id, label: x.label }))} onChange={(v) => set({ letters: v })} label="Kennzeichnung" />
          </div>
        </div>
        <div className="st-su-row">
          <label>Aderfarben</label>
          <div className="st-su-ctl">
            <Seg value={f.colours} options={COLOURS.map((x) => ({ value: x.id, label: x.label }))} onChange={(v) => set({ colours: v })} label="Aderfarben" />
          </div>
        </div>
        <div className="st-su-row">
          <label>Papier</label>
          <div className="st-su-ctl">
            <Seg value={f.paper} options={PAPERS.map((x) => ({ value: x.id, label: x.label }))} onChange={(v) => set({ paper: v })} label="Papier" />
          </div>
        </div>
        {text(
          "dir",
          "Ordner",
          <Btn onClick={() => void pickDir()} disabled={busy}>
            Wählen …
          </Btn>,
        )}
        <div className={`st-fx-more${err ? " is-error" : ""}`} role={err ? "alert" : undefined} title={err || problem}>
          {err || problem}
        </div>
        <div className="st-fx-foot">
          <Btn onClick={onCancel} disabled={busy}>
            Abbrechen
          </Btn>
          <Btn primary onClick={() => void go()} disabled={busy || !!problem}>
            Einrichten
          </Btn>
        </div>
      </div>
    </div>
  );
}
