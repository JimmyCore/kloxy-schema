// Window "Firmenprofil": company texts, logo and defaults that are written into the open schematic.

import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { useUi } from "../../state";
import { closePanel } from "../../shell/panels/index";
import { Row, PathPick } from "../PageDialogs";
import { proj, type CompanyInfo, type CompanyProfile, type SheetTypeRule } from "../ipc";
import { companyHint, labelsOk, newAttribute, parseLogoSize, removeAt, replaceAt, sheetRule, textRows, withSheetRule } from "../projectLogic";
import { afterChange, Btn, Note, RowAuto, Section, saveCompanyDir, useAction, Win } from "../projectUi";
import { AttrTable } from "./AttrTable";

export function CompanyPanel() {
  const [info, setInfo] = useState<CompanyInfo | null>(null);
  const [p, setP] = useState<CompanyProfile | null>(null);
  const [note, setNote] = useState("");
  const docOpen = useUi((s) => !!s.docName);
  const { err, setErr, busy, run } = useAction();
  const load = async (dir?: string) => {
    const x = await proj.companyInfo(dir);
    setInfo(x);
    setP(x.profile);
  };
  useEffect(() => {
    void run(() => load());
  }, []);
  const rows = textRows(p?.attributes ?? []);
  const set = (patch: Partial<CompanyProfile>) => p && setP({ ...p, ...patch });
  const persist = async () => {
    if (!p || !info) return;
    await proj.companySave(p, info.dir);
  };
  const go = (apply: boolean) =>
    run(async () => {
      await persist();
      setNote(`Firmenprofil gespeichert in ${info?.dir}.`);
      if (apply) {
        const r = await proj.companyApply(info?.dir);
        if (!r.ok) return setErr(r.message);
        await afterChange(r);
        setNote(r.message);
      }
      await load(info?.dir);
    });
  const pickDir = (reset: boolean) =>
    run(async () => {
      let dir: string | null = null;
      if (!reset) {
        const picked = await open({ directory: true, multiple: false, title: "Firmenordner wählen" });
        if (!picked || Array.isArray(picked)) return;
        dir = picked;
      }
      await proj.companySetDir(dir);
      saveCompanyDir(dir ?? "");
      setNote("");
      await load();
    });
  const pickLogo = () =>
    run(async () => {
      const png = await open({ multiple: false, title: "Logo wählen (PNG)", filters: [{ name: "PNG-Bild", extensions: ["png"] }] });
      if (!png || Array.isArray(png)) return;
      await persist();
      await proj.companySetLogo(png, info?.dir);
      setNote("Logo in den Firmenordner kopiert.");
      await load(info?.dir);
    });
  const headers = info?.header_names ?? [];
  const forms = info?.forms ?? [];
  const bad = labelsOk(rows);
  return (
    <Win
      title="Firmenprofil"
      width={680}
      height={470}
      hint={companyHint(note, info?.exists)}
      error={err || bad}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn disabled={busy || !p || !!bad} onClick={() => void go(false)} title="Im Firmenordner speichern">Speichern</Btn>
          <Btn primary disabled={busy || !p || !!bad || !docOpen} onClick={() => void go(true)} title={docOpen ? "Speichern und Logo und Firmentexte ins offene Schema schreiben" : "Kein Schema geöffnet"}>Anwenden</Btn>
        </>
      }
    >
      {!info || !p ? (
        <Note>Firmenprofil wird geladen …</Note>
      ) : (
        <>
          <Row label="Firmenordner">
            <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
              <div style={{ flex: 1, minWidth: 0 }}><PathPick value={info.dir} onPick={() => void pickDir(false)} /></div>
              <Btn onClick={() => void pickDir(true)} title="Wieder den Standardordner nehmen">Standard</Btn>
            </div>
          </Row>
          <Section>Firmentexte</Section>
          <AttrTable
            rows={rows}
            fields={[]}
            headers={headers}
            onChange={(i, a) => set({ attributes: replaceAt(p.attributes, i, a) })}
            onRemove={(i) => set({ attributes: removeAt(p.attributes, i) })}
          />
          <div style={{ padding: "0 var(--form-pad)" }}>
            <Btn onClick={() => set({ attributes: [...p.attributes, newAttribute()] })}>Text hinzufügen</Btn>
          </div>
          <Section>Logo</Section>
          <Row label="Bild (PNG)">
            <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
              <div style={{ flex: 1, minWidth: 0 }}><PathPick value={info.logo_path ?? ""} onPick={() => void pickLogo()} /></div>
              <Btn disabled={!p.logo_image} onClick={() => set({ logo_image: null })} title="Bild aus dem Profil nehmen">Entfernen</Btn>
            </div>
          </Row>
          <RowAuto label="Text-Logo">
            <textarea
              className="sg-input"
              rows={2}
              style={{ height: "auto", resize: "none", padding: "4px 8px" }}
              value={p.logo_lines.join("\n")}
              aria-label="Text-Logo"
              placeholder="Eine Zeile je Zeile des Logos; leer: das Logo des Schemas bleibt"
              onChange={(e) => set({ logo_lines: e.target.value.split("\n") })}
              onKeyDown={(e) => {
                if (e.key === "Enter") e.stopPropagation();
              }}
            />
          </RowAuto>
          <Row label="Grösse (pt)">
            <div style={{ display: "flex", gap: 16, alignItems: "center" }}>
              <input className="sg-input sg-mono" style={{ width: 80 }} value={String(p.logo_size)} aria-label="Logo-Grösse" onChange={(e) => {
                const v = parseLogoSize(e.target.value);
                if (v !== null) set({ logo_size: v });
              }} />
              <label className="sg-cb"><input type="checkbox" checked={p.logo_bold} onChange={(e) => set({ logo_bold: e.target.checked })} />fett</label>
            </div>
          </Row>
          <Note under>Ein Bild hat Vorrang vor dem Text-Logo.</Note>
          <Section>Vorgaben</Section>
          <Row label="Formular">
            <select className="sg-input" value={p.form ?? ""} aria-label="Standardformular" onChange={(e) => set({ form: e.target.value || null })}>
              <option value="">aus dem Formular-Ordner</option>
              {p.form && !forms.some((f) => f.path === p.form) && <option value={p.form}>{p.form}</option>}
              {forms.map((f) => (
                <option key={f.path} value={f.path}>{f.name}</option>
              ))}
            </select>
          </Row>
          <Row label="Automatisch">
            <label className="sg-cb"><input type="checkbox" checked={p.auto_apply} onChange={(e) => set({ auto_apply: e.target.checked })} />Beim Speichern eines Schemas anwenden</label>
          </Row>
          {info.macros.length > 0 && <Note under>Firmenmakros: {info.macros.join(", ")}</Note>}
          <Section>Blattarten</Section>
          <table className="sg-table" style={{ tableLayout: "fixed" }}>
            <colgroup>
              <col style={{ width: 160 }} />
              <col />
              <col style={{ width: 90 }} />
            </colgroup>
            <thead>
              <tr>
                <th>Blattart</th>
                <th>Formular</th>
                <th>DCC</th>
              </tr>
            </thead>
            <tbody>
              {info.sheet_types.map(([t, label, usual]) => {
                const rule = sheetRule(p.sheet_types, t);
                const put = (patch: Partial<SheetTypeRule>) => set({ sheet_types: withSheetRule(p.sheet_types, { ...rule, ...patch }) });
                return (
                  <tr key={t}>
                    <td>{label}</td>
                    <td>
                      <select className="sg-input" value={rule.form ?? ""} aria-label={`Formular ${label}`} onChange={(e) => put({ form: e.target.value || null })}>
                        <option value="">Standardformular</option>
                        {rule.form && !forms.some((f) => f.path === rule.form) && <option value={rule.form}>{rule.form}</option>}
                        {forms.map((f) => (
                          <option key={f.path} value={f.path}>{f.name}</option>
                        ))}
                      </select>
                    </td>
                    <td>
                      <input className="sg-input sg-mono" value={rule.dcc ?? ""} placeholder={usual} aria-label={`DCC ${label}`} onChange={(e) => put({ dcc: e.target.value.toUpperCase() })} />
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </>
      )}
    </Win>
  );
}
