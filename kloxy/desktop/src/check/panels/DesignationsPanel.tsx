import { useEffect, useState } from "react";
import { execKernel } from "../../commands/registry";
import { check, type DesigOut } from "../ipc";
import { view } from "../../state";
import { Row } from "../../project/PageDialogs";
import { closePanel } from "../../shell/panels/index";
import { Btn, Note, Section, useAction, Win } from "../../project/projectUi";

export function DesignationsPanel() {
  const [info, setInfo] = useState<DesigOut | null>(null);
  const [profile, setProfile] = useState("");
  const [note, setNote] = useState("");
  const { err, busy, run } = useAction();
  const load = (p?: string) =>
    run(async () => {
      const r = await check.designations(p);
      setInfo(r);
      setProfile(r.profile);
    });
  useEffect(() => {
    void load();
  }, []);
  const apply = () =>
    run(async () => {
      const r = await execKernel("proj.designations.apply", profile);
      if (!r.ok) throw r.message;
      setNote(r.message);
      setInfo(await check.designations(profile));
    });
  const issues = info?.issues ?? [];
  const documents = info?.documents ?? [];
  return (
    <Win
      title="Kennbuchstaben"
      width={560}
      height={440}
      hint={note || "Ein Kennbuchstabe je Gerätetyp (DIN 40719)."}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || issues.length === 0} onClick={() => void apply()} title="Schreibt die neuen Buchstaben in das Schema und nummeriert je Buchstabe neu (ein Rückgängig-Schritt)">Auf dieses Profil umstellen</Btn>
        </>
      }
    >
      <Row label="Profil">
        <select
          className="sg-input"
          value={profile}
          aria-label="Profil"
          disabled={!info}
          onChange={(e) => {
            setProfile(e.target.value);
            void load(e.target.value);
          }}
        >
          {(info?.profiles ?? []).map(([id, name]) => (
            <option key={id} value={id}>{name}{id === info?.current ? " (im Projekt)" : ""}</option>
          ))}
        </select>
      </Row>
      {info && !info.is_project && <Note>Kennbuchstaben gibt es nur in einem Schema, nicht im Einzelblatt.</Note>}
      {info?.is_project && issues.length === 0 && <Note under>Alle Kennzeichen entsprechen dem Profil.</Note>}
      {documents.length > 0 && (
        <>
          <Section>{documents.length} Befunde bei den Dokumenten</Section>
          <table className="sg-table">
            <thead><tr><th>Regel</th><th>Befund</th><th style={{ width: 60 }}>Blatt</th></tr></thead>
            <tbody>
              {documents.slice(0, 300).map((f) => (
                <tr key={f.idx} style={{ cursor: f.page > 0 ? "pointer" : undefined }} onClick={() => f.page > 0 && view.sheet?.scrollToPage(f.page)}>
                  <td>{f.rule}</td>
                  <td>{f.text}</td>
                  <td className="mono sg-muted">{f.page > 0 ? f.page : "–"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
      {issues.length > 0 && (
        <>
          <Section>{issues.length} Kennzeichen weichen ab</Section>
          <table className="sg-table">
            <thead><tr><th>Heute</th><th /><th>Nach Profil</th><th style={{ width: 60 }}>Blatt</th></tr></thead>
            <tbody>
              {issues.slice(0, 300).map((i) => (
                <tr key={i.ken} style={{ cursor: "pointer" }} onClick={() => view.sheet?.scrollToPage(i.page)}>
                  <td className="mono">{i.tag}</td>
                  <td className="sg-muted">→</td>
                  <td className="mono">{i.expected}</td>
                  <td className="mono sg-muted">{i.page > 0 ? i.page : "–"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {profile !== "din40719" && <Note>Vorschlag nach IEC 81346-2. Nur umstellen, wenn das Schema nicht mehr im Altprogramm bearbeitet wird.</Note>}
        </>
      )}
    </Win>
  );
}
