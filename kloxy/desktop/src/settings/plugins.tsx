// Editors that plug into the window where a plain control is not enough: the symbol libraries, the sheet design, the AI
// access, and the windows that edit a record (company profile, company standard). Everything else comes from the registry.

import type { ReactNode } from "react";
import { ProviderList } from "../ai/ProviderList";
import { Btn, Section } from "../project/projectUi";
import { effectiveTheme, setSheetPref, useSheetPref } from "../sheet";
import { openPanel } from "../shell/panels/index";
import { useUi } from "../state";
import { LibrariesPane } from "../symbols/LibrariesPane";
import { Check } from "./controls";
import type { RecordEditor } from "./valueControls";
import { SheetThemePicker } from "./SheetThemePicker";
import type { SettingDef, StandardStatus } from "./ipc";
import { CompanyStandardBlock, ProjectStandardBlock } from "./StandardBlocks";
import type { Extra } from "./windowLogic";

/** A part of the window that is no setting: drawn below the settings of its area, found by the search. */
/** What a part may use: the window's settings, the standard the project follows, and how to read them again. */
export interface ExtraContext {
  openVoice: () => void;
  defs: readonly SettingDef[];
  status: StandardStatus | null;
  reload: () => void;
}

export interface ExtraDef extends Extra {
  render: (ctx: ExtraContext) => ReactNode;
}

function SheetDesign() {
  const pref = useSheetPref();
  const theme = effectiveTheme(pref, useUi((u) => u.paperDark));
  return (
    <>
      <Section>Blatt-Design</Section>
      <SheetThemePicker />
      <Check checked={pref.glow ?? theme.glow.on} onChange={(v) => setSheetPref({ glow: v })} hint="Leichter Schein um Auswahl, Fang-Spur und Fangmarke; nur über dem Blatt, nicht im Druck">
        Schein (Glow)
      </Check>
    </>
  );
}

const link = (label: string, action: string, onClick: () => void): ReactNode => (
  <>
    <Section>{label}</Section>
    <div className="st-extra-row">
      <Btn onClick={onClick}>{action}</Btn>
    </div>
  </>
);

export const EXTRAS: ExtraDef[] = [
  { id: "extra.sheet_design", area: "program", scope: "user", label: "Blatt-Design", synonyms: ["Blattvorlage", "Vorlage", "Schein", "Glow", "Hauptraster", "Farben des Blatts"], render: () => <SheetDesign /> },
  { id: "extra.keys", area: "program", scope: "user", label: "Tastenkürzel", synonyms: ["Tasten", "Kürzel", "Shortcuts", "Hotkeys"], render: () => link("Tastenkürzel", "Liste anzeigen …", () => openPanel("app.keys")) },
  {
    id: "extra.ai_access",
    area: "ai",
    scope: "user",
    label: "KI-Zugang",
    synonyms: ["Anbieter", "Schlüssel", "API", "OpenAI", "Anthropic", "Modell"],
    render: () => (
      <>
        <Section>KI-Zugang</Section>
        <div className="pv-embed">
          <ProviderList />
        </div>
      </>
    ),
  },
  {
    id: "extra.standard_admin",
    area: "company",
    scope: "company",
    label: "Firmenstandard: Version und Änderungsprotokoll",
    synonyms: ["Version", "Protokoll", "Änderungsprotokoll", "Export", "Import", "Ausgeben", "Einlesen", "Firma einrichten", "Assistent", "Neue Firma"],
    counted: true,
    render: ({ defs, reload }) => <CompanyStandardBlock defs={defs} reload={reload} />,
  },
  {
    id: "extra.standard_follow",
    area: "company",
    scope: "project",
    label: "Firmenstandard des Projekts",
    synonyms: ["Version", "Unterschiede", "Aktualisieren", "Übernehmen", "Festhalten", "Firmenstandard verfügbar"],
    counted: true,
    render: ({ status, reload }) => <ProjectStandardBlock status={status} reload={reload} />,
  },
  { id: "extra.voice", area: "ai", scope: "user", label: "Sprachassistent", synonyms: ["Stimme", "Sprache", "Mikrofon", "Sprechen"], render: ({ openVoice }) => link("Sprachassistent", "Sprache einrichten …", openVoice) },
];

/** Settings a block replaces: the block is drawn in place of the setting, in the width of the list. */
export const BLOCKS: Record<string, () => ReactNode> = {
  "paths.libraries": () => <LibrariesPane />,
};

/** The window that edits a record better than a text box does. */
const RECORD_PANELS: Record<string, { panel: string; label: string }> = {
  attributes: { panel: "proj.company", label: "Firmenprofil …" },
  sheet_type_forms: { panel: "proj.company", label: "Firmenprofil …" },
  sheet_type_dccs: { panel: "proj.company", label: "Firmenprofil …" },
  text_styles: { panel: "check.standard.rules", label: "Firmenstandard …" },
  bands: { panel: "check.standard.rules", label: "Firmenstandard …" },
  symbol_map: { panel: "check.standard.rules", label: "Firmenstandard …" },
  symbol_roles: { panel: "check.standard.rules", label: "Firmenstandard …" },
};

export function recordEditor(name: string): RecordEditor | undefined {
  const p = RECORD_PANELS[name];
  return p && { label: p.label, open: () => openPanel(p.panel) };
}
