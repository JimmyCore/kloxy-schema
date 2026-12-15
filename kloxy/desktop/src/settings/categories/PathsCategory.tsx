// Settings category "Ordner": where forms, articles, company data, catalog and media live.

import { open } from "@tauri-apps/plugin-dialog";
import { createContext, useContext } from "react";
import { Btn, Note, RowAuto, Section } from "../../project/projectUi";
import { Check } from "../controls";
import type { Resolved, Settings, SettingsPatch } from "../ipc";
import { pathRowText } from "../settingsLogic";

/** Chosen folders that do not exist (`Resolved.missing`): the row shows them red, the default applies. */
const MissingDirs = createContext<string[]>([]);

function PathRow({ label, value, shown, onPick, onReset, hint }: { label: string; value: string; shown: string; onPick: (dir: string) => void; onReset: () => void; hint?: string }) {
  const { gone, title, text } = pathRowText(useContext(MissingDirs), value, shown);
  const pick = async () => {
    const dir = await open({ directory: true, multiple: false, title: label, defaultPath: value || shown || undefined });
    if (dir && !Array.isArray(dir)) onPick(dir);
  };
  return (
    <RowAuto label={label}>
      <div style={{ display: "grid", gap: 4, minWidth: 0 }}>
        <div style={{ display: "flex", gap: 6, alignItems: "center", minWidth: 0 }}>
          <div className="sg-input is-readonly sg-mono" title={title} style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", display: "block", lineHeight: "24px", color: gone ? "var(--danger)" : value ? "var(--ink)" : "var(--ink-muted)" }}>
            {text}
          </div>
          <Btn onClick={() => void pick()}>Ändern …</Btn>
          <Btn disabled={!value} onClick={onReset} title="Wieder die Vorgabe nehmen">Vorgabe</Btn>
        </div>
        {hint && <div className="sg-muted" style={{ fontSize: 11 }}>{hint}</div>}
      </div>
    </RowAuto>
  );
}

export function PathsCategory({ s, change, res }: { s: Settings; change: (p: SettingsPatch) => void; res: Resolved | null }) {
  return (
    <MissingDirs.Provider value={res?.missing ?? []}>
      <Section>Vorlagen und Daten</Section>
      <PathRow label="Formulare" value={s.paths.forms_dir} shown={res?.forms ?? ""} onPick={(d) => change({ paths: { forms_dir: d } })} onReset={() => change({ paths: { forms_dir: "" } })} />
      <PathRow label="Artikeldaten" value={s.paths.articles_dir} shown={res?.articles ?? ""} onPick={(d) => change({ paths: { articles_dir: d } })} onReset={() => change({ paths: { articles_dir: "" } })} />
      <PathRow label="Neues Schema" value={s.paths.template_project} shown="" onPick={(d) => change({ paths: { template_project: d } })} onReset={() => change({ paths: { template_project: "" } })} hint="Schemavorlage für neue Schemas (Ordner .ewf)" />
      <Section>Firma</Section>
      <PathRow label="Firmenordner" value={s.paths.company_dir} shown={res?.company ?? ""} onPick={(d) => change({ paths: { company_dir: d } })} onReset={() => change({ paths: { company_dir: "" } })} hint="Firmenprofil, Makros, Netze und Standard; kann eine Netzfreigabe sein" />
      <PathRow label="Katalog" value={s.paths.catalog_dir} shown={res?.catalog ?? ""} onPick={(d) => change({ paths: { catalog_dir: d } })} onReset={() => change({ paths: { catalog_dir: "" } })} hint="Aggregattypen und Produkte" />
      <PathRow label="Medien" value={s.paths.media_dir} shown={res?.media ?? ""} onPick={(d) => change({ paths: { media_dir: d } })} onReset={() => change({ paths: { media_dir: "" } })} hint="Ordner mit der Medientabelle (Medien.json)" />
      <Check checked={s.paths.catalog_manager} onChange={(v) => change({ paths: { catalog_manager: v } })}>Ich pflege den Firmenkatalog</Check>
      <Check checked={s.paths.standard_manager} onChange={(v) => change({ paths: { standard_manager: v } })}>Ich pflege den Firmenstandard</Check>
      <Note check>Wer in den Ordner schreiben darf, regeln die Rechte des Laufwerks.</Note>
    </MissingDirs.Provider>
  );
}
