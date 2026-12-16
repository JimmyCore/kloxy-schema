import { useEffect, useState } from "react";
import { changeSettings, getSettings } from "../../commands/settings";
import { check, type Standard } from "../ipc";
import { symbolsIpc, type RoleRow } from "../../symbols/ipc";
import { buildStandard, isDirty, setLock, TERMINAL_INSERT, toForm, type RulesForm } from "../checkLogic";
import { symbolsChanged } from "../../symbols/symbolCache";
import { Row } from "../../project/PageDialogs";
import { closePanel } from "../../shell/panels/index";
import { Btn, Note, Section, useAction, Win } from "../../project/projectUi";
import { InheritedChoice } from "../../settings/InheritedChoice";
import { useSettings } from "../../settings/controls";
import { Check } from "./Check";
import { RoleTable } from "./RoleTable";

// the role "maintains the company standard" lives in the settings (file in the user folder), not in browser storage
const isManager = () => getSettings()?.paths.standard_manager ?? false;

export function StandardRulesPanel() {
  const [settings] = useSettings();
  const [f, setF] = useState<RulesForm | null>(null);
  const [roleRows, setRoleRows] = useState<RoleRow[] | null>(null);
  const [manager, setManager] = useState(isManager());
  const [msg, setMsg] = useState("");
  const { err, busy, run } = useAction();
  const load = () =>
    run(async () => {
      setF(toForm(await check.stdGet()));
      setMsg("");
    });
  useEffect(() => {
    void load();
    symbolsIpc.roles(true).then(setRoleRows, () => setRoleRows([]));
  }, []);
  const setManagerFlag = (v: boolean) => {
    setManager(v);
    void changeSettings({ paths: { standard_manager: v } }).catch(() => undefined);
  };
  if (!f) {
    return (
      <Win title="Firmenstandard" width={620} error={err} onClose={closePanel} footer={<Btn onClick={closePanel}>Schliessen</Btn>}>
        <Note>Wird gelesen …</Note>
      </Win>
    );
  }
  const upd = (p: Partial<RulesForm>) => setF({ ...f, ...p });
  const upStd = (p: Partial<Standard>) => upd({ draft: { ...f.draft, ...p } });
  const built = buildStandard(f);
  const dirty = isDirty(built, f);
  const learn = () =>
    run(async () => {
      if (typeof built === "string") throw built;
      const l = await check.stdLearn(built);
      setF(toForm(f.e, f.note || "Werte aus Schema übernommen", l));
      setMsg("Werte übernommen: prüfen und speichern.");
    });
  const saveIt = () =>
    run(async () => {
      if (typeof built === "string") throw built;
      const e = await check.stdSave(built, f.note);
      setF(toForm(e));
      // parts bar, quick pick and thumbnails take the new roles
      symbolsChanged();
      symbolsIpc.roles(true).then(setRoleRows, () => undefined);
      setMsg(`Gespeichert als Version ${e.standard.version}.`);
    });
  const s = f.draft;
  const grid = (cols: string): React.CSSProperties => ({ display: "grid", gridTemplateColumns: cols, gap: 8, alignItems: "center", padding: "0 var(--form-pad)" });
  return (
    <Win
      title="Firmenstandard"
      width={640}
      height={560}
      hint={msg || (typeof built === "string" ? built : undefined)}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn disabled={busy || !manager} onClick={() => void learn()} title="Häufigste Textgrössen, Schriften und Strichstärke des geöffneten Schemas">Aus Schema übernehmen</Btn>
          <Btn disabled={busy} onClick={() => void load()} title="Änderungen verwerfen und den gespeicherten Stand lesen">Neu laden</Btn>
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || !manager || !dirty || typeof built === "string"} onClick={() => void saveIt()}>{`Als Version ${s.version + 1} speichern`}</Btn>
        </>
      }
    >
      <Section>Ablage</Section>
      <Row label="Datei"><span className="sg-mono sg-muted" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", userSelect: "text" }} title={f.e.dir}>{f.e.dir}</span></Row>
      <Row label="Version"><span className="sg-mono">{f.e.exists ? s.version : "noch nicht gespeichert"}</span></Row>
      <Check label="Ich pflege den Firmenstandard (Standardverwalter)" checked={manager} onChange={setManagerFlag} />
      <Note check>Nur dann lassen sich die Regeln ändern.</Note>
      <fieldset disabled={!manager} style={{ border: 0, padding: 0, margin: 0, display: "grid", gap: 8, minWidth: 0 }}>
        <Row label="Name"><input className="sg-input" value={s.name} aria-label="Name" onChange={(e) => upStd({ name: e.target.value })} /></Row>
        <Section>Texte der Geräte</Section>
        <Check label="Textgrössen und Schriften prüfen" checked={s.check_texts} onChange={(v) => upStd({ check_texts: v })} />
        <Note check>Leer = beliebig.</Note>
        <div className="sg-muted" style={{ ...grid("170px 84px 140px 120px"), fontSize: 11 }}><span>Textart</span><span>Grösse pt</span><span>Schrift</span><span>Schnitt</span></div>
        {f.e.text_kinds.map(([k, name], i) => (
          <div key={k} style={grid("170px 84px 140px 120px")}>
            <span>{name}</span>
            <input className="sg-input sg-mono" value={f.sizes[i]} aria-label={`${name}: Grösse`} onChange={(e) => upd({ sizes: f.sizes.map((x, j) => (j === i ? e.target.value : x)) })} />
            <input className="sg-input" value={f.fonts[i]} aria-label={`${name}: Schrift`} onChange={(e) => upd({ fonts: f.fonts.map((x, j) => (j === i ? e.target.value : x)) })} />
            <select className="sg-input" value={f.bold[i]} aria-label={`${name}: Schnitt`} onChange={(e) => upd({ bold: f.bold.map((x, j) => (j === i ? Number(e.target.value) : x)) })}>
              <option value={0}>beliebig</option>
              <option value={1}>normal</option>
              <option value={2}>fett</option>
            </select>
          </div>
        ))}
        <Section>Leitungen</Section>
        <Check label="Strichstärke der Leitungen prüfen" checked={s.check_wires} onChange={(v) => upStd({ check_wires: v })} />
        <Row label="Strichstärke pt"><input className="sg-input sg-mono" style={{ width: 84 }} value={f.wire} aria-label="Strichstärke" onChange={(e) => upd({ wire: e.target.value })} /></Row>
        <Section>Raster</Section>
        <Check label="Geräte im Raster" checked={s.check_grid} onChange={(v) => upStd({ check_grid: v })} />
        <Note check>Gemessen am ersten Anschluss jedes Geräts; Klemmen und Verweise zählen nicht.</Note>
        <Row label="Raster pt"><input className="sg-input sg-mono" style={{ width: 84 }} value={f.grid} aria-label="Raster" onChange={(e) => upd({ grid: e.target.value })} /></Row>
        <Section>Klemmen</Section>
        <Check label="Klemmen einer Leiste auf einer Linie" checked={s.check_terminals} onChange={(v) => upStd({ check_terminals: v })} />
        <Note check>Klemmenlinie = häufigste Höhe je Blatt und Leiste.</Note>
        <Row label="Toleranz pt"><input className="sg-input sg-mono" style={{ width: 84 }} value={f.tol} aria-label="Klemmen-Toleranz" onChange={(e) => upd({ tol: e.target.value })} /></Row>
        {settings && <InheritedChoice setting={settings.choices["numbering.terminal_insert"]} value={s.terminal_insert ?? null} inherited="Programmvorgabe übernehmen"
          onChange={(value) => upStd({ terminal_insert: value ?? undefined, locks: setLock(s.locks, TERMINAL_INSERT, value !== null && s.locks.includes(TERMINAL_INSERT)) })} />}
        <label className="sg-check">
          <input type="checkbox" checked={s.locks.includes(TERMINAL_INSERT)} disabled={!s.terminal_insert} onChange={(e) => upStd({ locks: setLock(s.locks, TERMINAL_INSERT, e.target.checked) })} />
          Klemmennummerierung für Projekte sperren
        </label>
        <Section>Feldabgänge</Section>
        <Check label="Mehradrige Kabel in festem Abstand unter der Klemmenlinie" checked={s.check_bands} onChange={(v) => upStd({ check_bands: v })} />
        <Note check>Klemmen, darunter Kabel, darunter Feldgerät.</Note>
        <Row label="Kabel pt"><input className="sg-input sg-mono" style={{ width: 84 }} value={f.cable} aria-label="Kabelabstand" onChange={(e) => upd({ cable: e.target.value })} /></Row>
        <Row label="Feldgerät pt"><input className="sg-input sg-mono" style={{ width: 84 }} value={f.device} aria-label="Geräteabstand" onChange={(e) => upd({ device: e.target.value })} /></Row>
        <Section>Kennzeichnung</Section>
        <Check label="Kennbuchstaben nach Profil" checked={s.check_tags} onChange={(v) => upStd({ check_tags: v })} />
        <Row label="Profil">
          <select className="sg-input" value={s.tag_profile} aria-label="Profil" onChange={(e) => upStd({ tag_profile: e.target.value })}>
            {f.e.profiles.map(([id, name]) => (
              <option key={id} value={id}>{name}</option>
            ))}
          </select>
        </Row>
        <Section>Symbolstil</Section>
        <Check label="Alte Symbole durch Firmensymbole ersetzen" checked={s.check_symbols} onChange={(v) => upStd({ check_symbols: v })} />
        <Note check>Symbol-Id alt → neu (z. B. ETM017 → FAM101), nur bei gleicher Anschlusslage.</Note>
        {f.map.map(([a, b], i) => (
          <div key={i} style={grid("110px 20px 110px auto")}>
            <input className="sg-input sg-mono" value={a} placeholder="alt" aria-label="Symbol alt" onChange={(e) => upd({ map: f.map.map((m, j) => (j === i ? [e.target.value, m[1]] : m)) })} />
            <span className="sg-muted">→</span>
            <input className="sg-input sg-mono" value={b} placeholder="neu" aria-label="Symbol neu" onChange={(e) => upd({ map: f.map.map((m, j) => (j === i ? [m[0], e.target.value] : m)) })} />
            <span><Btn onClick={() => upd({ map: f.map.filter((_, j) => j !== i) })} title="Zuordnung entfernen">Entfernen</Btn></span>
          </div>
        ))}
        <div style={{ padding: "0 var(--form-pad)" }}><Btn onClick={() => upd({ map: [...f.map, ["", ""]] })}>Zuordnung hinzufügen</Btn></div>
        <Section>Symbole Elektro</Section>
        <RoleTable
          rows={roleRows}
          roles={f.roles}
          scales={f.scales}
          onChange={(key, id) => upd({ roles: { ...f.roles, [key]: id } })}
          onScale={(key, percent) => upd({ scales: { ...f.scales, [key]: percent } })}
        />
        <Section>Ordnervorlage</Section>
        <Note>Ein Ordner je Zeile.</Note>
        <div style={{ padding: "0 var(--form-pad)" }}>
          <textarea className="sg-input" rows={5} style={{ height: "auto", padding: 6, font: "inherit", resize: "vertical" }} value={f.folders} aria-label="Ordnervorlage" onChange={(e) => upd({ folders: e.target.value })} />
        </div>
      </fieldset>
      <Section>Speichern</Section>
      {manager && <Row label="Notiz"><input className="sg-input" value={f.note} placeholder="Was hat sich geändert?" aria-label="Notiz" onChange={(e) => upd({ note: e.target.value })} /></Row>}
      {s.log.length > 0 && (
        <>
          <Section>Änderungen</Section>
          {s.log.slice(-6).reverse().map((l) => (
            <Row key={l.version} label={`Version ${l.version}`}><span>{`${l.date}  ${l.note}`}</span></Row>
          ))}
        </>
      )}
    </Win>
  );
}
