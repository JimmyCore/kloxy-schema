// Editors that plug into the window where a plain control is not enough: the symbol libraries, the sheet design, the AI
// access, the account and the users of the company, and the windows that edit a record (company profile, company
// standard). Everything else comes from the registry.

import type { ReactNode } from "react";
import { ProviderList } from "../ai/ProviderList";
import { Btn } from "../project/projectUi";
import { effectiveTheme, setSheetPref, useSheetPref } from "../sheet";
import { openPanel } from "../shell/panels/index";
import { useUi } from "../state";
import type { SignedIn } from "../users/ipc";
import { AccountBlock, UsersBlock, type UsersStage } from "../users/UsersBlocks";
import { LibrariesPane } from "../symbols/LibrariesPane";
import { Check } from "./controls";
import type { RecordEditor } from "./valueControls";
import { SheetColorsEditor, type ColorDraft } from "./SheetColorsEditor";
import { colorFields, colorKeys } from "../sheet/sheetColors";
import { SheetThemePicker } from "./SheetThemePicker";
import type { SettingDef, StandardStatus } from "./ipc";
import { CompanyStandardBlock, ProjectStandardBlock } from "./StandardBlocks";
import type { Extra } from "./windowLogic";

/** What a part may use: the window's settings, the standard the project follows, and how to read them again. */
export interface ExtraContext {
  openVoice: () => void;
  defs: readonly SettingDef[];
  status: StandardStatus | null;
  reload: () => void;
  who: SignedIn | null;
  users: UsersStage;
  colors: ColorDraft;
}

export interface ExtraDef extends Extra {
  render: (ctx: ExtraContext) => ReactNode;
}

function SheetDesign() {
  const pref = useSheetPref();
  const theme = effectiveTheme(pref, useUi((u) => u.paperDark));
  return (
    <>
      <SheetThemePicker />
      <Check checked={pref.glow ?? theme.glow.on} onChange={(v) => setSheetPref({ glow: v })} hint="Leichter Schein um Auswahl, Fang-Spur und Fangmarke; nur über dem Blatt, nicht im Druck">
        Schein (Glow)
      </Check>
    </>
  );
}

const link = (action: string, onClick: () => void): ReactNode => (
  <div className="st-extra-row">
    <Btn onClick={onClick}>{action}</Btn>
  </div>
);

export const EXTRAS: ExtraDef[] = [
  { id: "extra.account", area: "account", scope: "user", section: "", page: { label: "Konto", rank: -1 }, label: "Angemeldet als", synonyms: ["Benutzer", "Anmelden", "Rollen", "Name", "Kürzel", "Wechseln"], render: ({ who }) => <AccountBlock who={who} /> },
  { id: "extra.users", area: "users", scope: "company", section: "", page: { label: "Benutzer", rank: 1.5 }, label: "Benutzer der Firma", synonyms: ["Rollen", "Rechte", "Konto", "Kürzel", "Administrator", "Standardpfleger", "Katalogpfleger"], render: ({ users }) => <UsersBlock stage={users} /> },
  {
    id: "extra.sheet_colors", area: "sheet_colors", scope: "user", section: "", page: { label: "Blattfarben", rank: 6.5 },
    label: "Blattfarben", synonyms: ["Rasterfarben", "Rasterfarbe", "Blattfarbe", "Leitungsfarbe", ...colorKeys.map((k) => colorFields[k].label)],
    render: ({ colors }) => <SheetColorsEditor {...colors} />,
  },
  { id: "extra.sheet_design", area: "display", scope: "user", section: "Blatt-Design", label: "Blatt-Design", synonyms: ["Blattvorlage", "Vorlage", "Schein", "Glow", "Hauptraster", "Farben des Blatts"], render: () => <SheetDesign /> },
  {
    id: "extra.keys",
    area: "keys",
    scope: "user",
    section: "",
    page: { label: "Tastenkürzel", rank: 12 },
    label: "Tastenkürzel",
    synonyms: ["Tasten", "Kürzel", "Shortcuts", "Hotkeys"],
    render: () => link("Liste anzeigen …", () => openPanel("app.keys")),
  },
  {
    id: "extra.ai_access",
    area: "ai",
    scope: "user",
    section: "Zugang",
    first: true,
    label: "KI-Zugang",
    synonyms: ["Anbieter", "Schlüssel", "API", "OpenAI", "Anthropic", "Modell"],
    render: () => (
      <div className="pv-embed">
        <ProviderList />
      </div>
    ),
  },
  { id: "extra.voice", area: "ai", scope: "user", section: "Sprache", label: "Sprachassistent", synonyms: ["Stimme", "Sprache", "Mikrofon", "Sprechen"], render: ({ openVoice }) => link("Sprache einrichten …", openVoice) },
  {
    id: "extra.standard_admin",
    area: "general",
    scope: "company",
    section: "",
    page: { label: "Allgemein", rank: 0 },
    label: "Firmenstandard: Version und Änderungsprotokoll",
    synonyms: ["Version", "Protokoll", "Änderungsprotokoll", "Export", "Import", "Ausgeben", "Einlesen", "Firma einrichten", "Assistent", "Neue Firma"],
    render: ({ defs, reload }) => <CompanyStandardBlock defs={defs} reload={reload} />,
  },
  {
    id: "extra.standard_follow",
    area: "general",
    scope: "project",
    section: "Firmenstandard",
    first: true,
    label: "Firmenstandard des Projekts",
    synonyms: ["Version", "Unterschiede", "Aktualisieren", "Übernehmen", "Festhalten", "Firmenstandard verfügbar"],
    render: ({ status, reload }) => <ProjectStandardBlock status={status} reload={reload} />,
  },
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
  symbol_scales: { panel: "check.standard.rules", label: "Firmenstandard …" },
};

export function recordEditor(name: string): RecordEditor | undefined {
  const p = RECORD_PANELS[name];
  return p && { label: p.label, open: () => openPanel(p.panel) };
}
