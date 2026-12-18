// Fenster der Revisionen. Die Fachlogik liegt im Kern (`kxcore::lists`); hier stehen nur Eingaben und Anzeige. Die
// Listen haben einen eigenen Reiter (`lists/Lists.tsx`).

import { useEffect, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { proj, type ChangeRec, type RevInfo, type RevOut, type RevRow, type RevSettings } from "./ipc";
import { Row } from "./PageDialogs";
import { closePanel } from "../shell/panels/index";
import { askGate, GATE_MARK } from "../commands/gate";
import { afterChange, Btn, Note, Section, useAction, Win } from "./projectUi";

const fmtDate = (d: string) => {
  const p = d.split("-");
  return p.length === 3 && p[0].length === 4 ? `${p[2]}.${p[1]}.${p[0].slice(2)}` : d;
};

// ================================================================== Revisionen

const SCHEMES: [RevSettings["scheme"], string][] = [["letters", "Buchstaben (A, B, C …)"], ["numbers", "Zahlen (01, 02 …)"], ["list", "Eigene Liste"]];

function RevSettingsForm({ s, onChange }: { s: RevSettings; onChange: (s: RevSettings) => void }) {
  const set = (p: Partial<RevSettings>) => onChange({ ...s, ...p });
  const check = (label: string, key: "index_changed_only" | "sheet_enabled" | "title_block" | "clouds") => (
    <label className="sg-check"><input type="checkbox" checked={s[key]} onChange={(e) => set({ [key]: e.target.checked })} />{label}</label>
  );
  return (
    <>
      <Row label="Index">
        <select className="sg-input" value={s.scheme} aria-label="Index-Verfahren" onChange={(e) => set({ scheme: e.target.value as RevSettings["scheme"] })}>
          {SCHEMES.map(([id, t]) => (
            <option key={id} value={id}>{t}</option>
          ))}
        </select>
      </Row>
      {s.scheme === "numbers" && <Row label="Stellen"><input className="sg-input sg-mono" value={String(s.width)} aria-label="Stellen" onChange={(e) => /^\d{0,2}$/.test(e.target.value) && set({ width: parseInt(e.target.value || "1", 10) })} /></Row>}
      {s.scheme === "list" && <Row label="Liste"><input className="sg-input" value={s.list} aria-label="Indexliste" placeholder="A, B, C" onChange={(e) => set({ list: e.target.value })} /></Row>}
      <Row label="Erster Stand"><input className="sg-input sg-mono" value={s.base_index} aria-label="Index des ersten Stands" onChange={(e) => set({ base_index: e.target.value })} /></Row>
      <Row label="Stufen"><input className="sg-input" value={s.statuses.join(", ")} aria-label="Stufen" onChange={(e) => set({ statuses: e.target.value.split(",").map((x) => x.trim()).filter(Boolean) })} /></Row>
      <Row label="Name"><input className="sg-input" value={s.author} aria-label="Name" onChange={(e) => set({ author: e.target.value })} /></Row>
      <Row label="Änderungsblatt"><input className="sg-input" value={s.sheet_title} aria-label="Titel des Änderungsblatts" onChange={(e) => set({ sheet_title: e.target.value })} /></Row>
      {check("Nur Blätter mit Änderungen bekommen den neuen Index", "index_changed_only")}
      {check("Änderungsblatt anlegen und erneuern", "sheet_enabled")}
      {check("Änderungen ins Schriftfeld eintragen", "title_block")}
      {check("Beim Freigeben Revisionswolken zeichnen", "clouds")}
      <Note>Die letzte Stufe gibt die Revision frei.</Note>
    </>
  );
}

export function RevisionsPanel() {
  const [info, setInfo] = useState<RevInfo | null>(null);
  const [sel, setSel] = useState("");
  const [entries, setEntries] = useState<ChangeRec[]>([]);
  const [title, setTitle] = useState("");
  const [date, setDate] = useState("");
  const [author, setAuthor] = useState("");
  const [mPage, setMPage] = useState("");
  const [mText, setMText] = useState("");
  const [withOpen, setWithOpen] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [edit, setEdit] = useState<{ title: string; date: string; author: string } | null>(null);
  const [cfg, setCfg] = useState<RevSettings | null>(null);
  const [note, setNote] = useState("");
  const { err, busy, run } = useAction();

  const take = (i: RevInfo, keep = sel) => {
    setInfo(i);
    const id = i.revisions.some((r) => r.id === keep) ? keep : (i.open ?? i.revisions[i.revisions.length - 1]?.id ?? "");
    setSel(id);
    const r = i.revisions.find((x) => x.id === id);
    setEdit(r ? { title: r.title, date: r.date, author: r.author } : null);
    return id;
  };
  const loadEntries = async (id: string) => setEntries(id ? await proj.revEntries(id) : []);
  const load = async () => {
    const i = await proj.revisions();
    await loadEntries(take(i));
  };
  useEffect(() => {
    void run(load);
  }, []);
  const pick = (r: RevRow) =>
    run(async () => {
      setSel(r.id);
      setEdit({ title: r.title, date: r.date, author: r.author });
      await loadEntries(r.id);
    });
  /** Eine Änderung ausführen und das Ergebnis übernehmen. */
  const act = async (f: () => Promise<RevOut>): Promise<boolean> => {
    let ok = false;
    await run(async () => {
      setConfirm(false);
      const r = await f();
      await afterChange(r);
      setNote(r.message);
      await loadEntries(take(r.info));
      ok = true;
    });
    return ok;
  };

  /** Freigeben: hält ein rotes Prüftor an, fragt der Dialog nach der Begründung und die Freigabe läuft damit noch einmal. */
  const [workshop, setWorkshop] = useState(false);
  const release = (reason?: string): Promise<void> =>
    run(async () => {
      setConfirm(false);
      try {
        const r = await proj.revRelease(reason, workshop);
        await afterChange(r);
        setNote(r.message);
        await loadEntries(take(r.info));
      } catch (e) {
        if (!String(e).includes(GATE_MARK)) throw e;
        askGate(String(e), release);
      }
    });

  const open = info?.revisions.find((r) => r.id === info.open);
  const stages = info?.settings.statuses ?? [];
  const lastStage = open ? stages.indexOf(open.status) + 1 >= stages.length : true;
  const selected = info?.revisions.find((r) => r.id === sel);

  if (cfg && info) {
    return (
      <Win
        title="Revisionen: Einstellungen"
        width={520}
        error={err}
        onClose={() => setCfg(null)}
        footer={
          <>
            <Btn onClick={() => setCfg(null)}>Zurück</Btn>
            <Btn primary disabled={busy || cfg.statuses.length === 0} onClick={() => void act(() => proj.revSettingsSet(cfg)).then((ok) => ok && setCfg(null))}>Speichern</Btn>
          </>
        }
      >
        <RevSettingsForm s={cfg} onChange={setCfg} />
      </Win>
    );
  }

  return (
    <Win
      title="Revisionen"
      width={780}
      height={500}
      hint={note || undefined}
      error={err}
      onClose={closePanel}
      footer={
        <>
          {info?.tracking && <Btn onClick={() => setCfg(info.settings)} title="Index-Verfahren, Stufen, Änderungsblatt">Einstellungen …</Btn>}
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
        </>
      }
    >
      {!info ? (
        <Note>Revisionen werden geladen …</Note>
      ) : !info.available ? (
        <Note>Revisionen gibt es nur in einem Schema, nicht im Einzelblatt.</Note>
      ) : !info.tracking ? (
        <div style={{ padding: "0 var(--form-pad)", display: "grid", gap: 10, justifyItems: "start" }}>
          <span>Die Revisionsverwaltung läuft noch nicht. Beim Starten wird das Schema gespeichert und der heutige Stand als Ausgangsstand gesichert.</span>
          <Btn primary disabled={busy} onClick={() => void act(() => proj.revStart())}>Revisionsverwaltung starten</Btn>
        </div>
      ) : (
        <>
          {info.interrupted && (
            <div style={{ padding: "0 var(--form-pad) 8px", display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
              <span>Eine frühere Freigabe wurde unterbrochen. Der Stand vor der Freigabe liegt noch gesichert vor.</span>
              <Btn primary disabled={busy} onClick={() => void act(() => proj.revRecover())} title="Schemadateien aus der Sicherung zurückspielen und Reste aufräumen; ungespeicherte Änderungen gehen verloren">Stand wiederherstellen</Btn>
            </div>
          )}
          <Note>
            Stand {info.current_index || "–"}
            {open ? `, offen: Index ${open.index}, ${open.status}, ${open.changes} ${open.changes === 1 ? "Änderung" : "Änderungen"}` : `, nächster Index ${info.next_index}`}
            {info.sheet_page ? `, Änderungsblatt auf Blatt ${info.sheet_page}` : ""}
          </Note>
          {open ? (
            <div style={{ padding: "0 var(--form-pad)", display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
              <Btn disabled={busy} onClick={() => void act(() => proj.revRefresh())} title="Änderungen gegen den letzten freigegebenen Stand neu erfassen">Aktualisieren</Btn>
              <Btn disabled={busy || lastStage} onClick={() => void act(() => proj.revAdvance())} title="Nächste Stufe der Revision">Weiter: {stages[stages.indexOf(open.status) + 1] ?? "–"}</Btn>
              <label><input type="checkbox" disabled={busy || confirm} checked={workshop} onChange={e => setWorkshop(e.target.checked)} /> Werkstattpaket mit Prüfbericht sichern</label>
              {confirm ? (
                <Btn primary disabled={busy} onClick={() => void release()} title="Index auf die Blätter, Änderungsblatt, Schriftfeld, Schema speichern, Stand sichern">Wirklich freigeben</Btn>
              ) : (
                <Btn disabled={busy} onClick={() => setConfirm(true)}>Freigeben …</Btn>
              )}
              <span style={{ width: 8 }} />
              <Btn disabled={busy} onClick={() => void act(() => proj.revWriteFields(withOpen))} title="Änderungen in die Zeilen Änderung, Datum, Visum der Schriftfelder schreiben">Schriftfeld schreiben</Btn>
              <label className="sg-cb"><input type="checkbox" checked={withOpen} onChange={(e) => setWithOpen(e.target.checked)} />mit offener Revision</label>
            </div>
          ) : (
            <>
              <Section>Neue Revision</Section>
              <div style={{ padding: "0 var(--form-pad)", display: "grid", gridTemplateColumns: "1fr 110px 140px auto", gap: 8 }}>
                <input className="sg-input" value={title} placeholder="Text der Änderung" aria-label="Text" onChange={(e) => setTitle(e.target.value)} />
                <input className="sg-input sg-mono" value={date} placeholder="JJJJ-MM-TT" aria-label="Datum" onChange={(e) => setDate(e.target.value)} />
                <input className="sg-input" value={author} placeholder={info.settings.author || "Name"} aria-label="Name" onChange={(e) => setAuthor(e.target.value)} />
                <Btn primary disabled={busy} onClick={() => void act(() => proj.revNew(title, date || undefined, author || undefined)).then((ok) => ok && setTitle(""))}>Beginnen</Btn>
              </div>
              <div style={{ padding: "0 var(--form-pad)", display: "flex", gap: 8 }}>
                <Btn disabled={busy || info.revisions.length < 2 || info.revisions[info.revisions.length - 1]?.workshop} onClick={() => void act(() => proj.revReopen())} title="Die letzte freigegebene Revision wieder öffnen">Letzte wieder öffnen</Btn>
                <Btn disabled={busy} onClick={() => void act(() => proj.revWriteFields(false))} title="Änderungen der freigegebenen Revisionen in die Schriftfelder schreiben">Schriftfeld schreiben</Btn>
              </div>
            </>
          )}
          <Section>Revisionen</Section>
          <table className="sg-table" style={{ tableLayout: "fixed" }}>
            <colgroup><col style={{ width: 56 }} /><col style={{ width: 84 }} /><col style={{ width: 120 }} /><col /><col style={{ width: 110 }} /><col style={{ width: 70 }} /></colgroup>
            <thead>
              <tr><th style={{ paddingLeft: "var(--form-pad)" }}>Index</th><th>Datum</th><th>Name</th><th>Text</th><th>Stufe</th><th style={{ paddingRight: "var(--form-pad)" }}>Änd.</th></tr>
            </thead>
            <tbody>
              {[...info.revisions].reverse().map((r) => (
                <tr key={r.id} className={r.id === sel ? "is-selected" : ""} onClick={() => void pick(r)} style={{ cursor: "default" }}>
                  <td className="mono" style={{ paddingLeft: "var(--form-pad)" }}>{r.index}</td>
                  <td className="mono">{fmtDate(r.date)}</td>
                  <td style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{r.author}</td>
                  <td style={{ overflow: "hidden", textOverflow: "ellipsis" }} title={r.title}>{r.title}</td>
                  <td>{r.frozen ? "freigegeben" : r.status}</td>
                  <td className="mono" style={{ paddingRight: "var(--form-pad)" }}>{r.changes}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {selected && (
            <>
              {selected.workshop && <Btn disabled={busy} onClick={() => void run(async () => {
                const path = await save({ defaultPath: "Werkstatt-" + selected.id + ".zip", filters: [{name:"ZIP", extensions:["zip"]}] });
                if (!path) return;
                await proj.revWorkshop(selected.id, path);
                setNote("Werkstattpaket gespeichert.");
              })}>Werkstattpaket exportieren</Btn>}
              <Section>Änderungen in Index {selected.index}</Section>
              <table className="sg-table" style={{ tableLayout: "fixed" }}>
                <colgroup><col style={{ width: 56 }} /><col style={{ width: 84 }} /><col /></colgroup>
                <thead>
                  <tr><th style={{ paddingLeft: "var(--form-pad)" }}>Blatt</th><th>Art</th><th style={{ paddingRight: "var(--form-pad)" }}>Änderung</th></tr>
                </thead>
                <tbody>
                  {entries.map((c, i) => (
                    <tr key={i} style={c.excluded ? { opacity: 0.5, textDecoration: "line-through" } : undefined}>
                      <td className="mono" style={{ paddingLeft: "var(--form-pad)" }}>{c.page || "–"}</td>
                      <td>{c.kind}</td>
                      <td style={{ overflow: "hidden", textOverflow: "ellipsis", paddingRight: "var(--form-pad)" }} title={c.what}>{c.what}</td>
                    </tr>
                  ))}
                  {entries.length === 0 && <tr><td colSpan={3} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Keine Änderungen erfasst.</td></tr>}
                </tbody>
              </table>
              {open && selected.id === open.id && (
                <>
                  <Section>Änderung von Hand eintragen</Section>
                  <div style={{ padding: "0 var(--form-pad)", display: "grid", gridTemplateColumns: "70px 1fr auto", gap: 8 }}>
                    <input className="sg-input sg-mono" value={mPage} placeholder="Blatt" aria-label="Blatt" onChange={(e) => /^\d*$/.test(e.target.value) && setMPage(e.target.value)} />
                    <input className="sg-input" value={mText} placeholder="Was wurde geändert?" aria-label="Text der Änderung" onChange={(e) => setMText(e.target.value)} />
                    <Btn disabled={busy || !mText.trim()} onClick={() => void act(() => proj.revAddManual(parseInt(mPage || "0", 10), mText)).then((ok) => ok && setMText(""))}>Eintragen</Btn>
                  </div>
                  <Note>Blatt leer lassen für eine allgemeine Änderung.</Note>
                </>
              )}
              {edit && (
                <>
                  <Section>Revision {selected.index} ändern</Section>
                  <div style={{ padding: "0 var(--form-pad)", display: "grid", gridTemplateColumns: "1fr 110px 140px auto", gap: 8 }}>
                    <input className="sg-input" value={edit.title} aria-label="Text" onChange={(e) => setEdit({ ...edit, title: e.target.value })} />
                    <input className="sg-input sg-mono" value={edit.date} aria-label="Datum" onChange={(e) => setEdit({ ...edit, date: e.target.value })} />
                    <input className="sg-input" value={edit.author} aria-label="Name" onChange={(e) => setEdit({ ...edit, author: e.target.value })} />
                    <Btn disabled={busy || (edit.title === selected.title && edit.date === selected.date && edit.author === selected.author)} onClick={() => void act(() => proj.revEdit(selected.id, edit))} title="Text, Datum und Name ändern; Änderungsblatt und Schriftfeld werden erneuert">Übernehmen</Btn>
                  </div>
                </>
              )}
            </>
          )}
        </>
      )}
    </Win>
  );
}
