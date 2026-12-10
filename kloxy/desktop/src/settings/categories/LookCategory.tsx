// Settings category "Darstellung": colours, sheet template, scrolling.

import { setPaperChoice } from "../../commands/settings";
import { chooseScheme, SCHEMES, type SchemeId } from "../../commands/scheme";
import { effectiveTheme, setSheetPref, useSheetPref } from "../../sheet";
import { Row } from "../../project/PageDialogs";
import { Section } from "../../project/projectUi";
import { Check, Seg } from "../controls";
import type { Settings, SettingsPatch } from "../ipc";
import { SheetThemePicker } from "../SheetThemePicker";

export function LookCategory({ s, change, pref, theme }: { s: Settings; change: (p: SettingsPatch) => void; pref: ReturnType<typeof useSheetPref>; theme: ReturnType<typeof effectiveTheme> }) {
  return (
    <>
      <Section>Farben</Section>
      <Row label="Farbschema">
        <select className="sg-input" aria-label="Farbschema" value={s.ui.scheme || "standard"} onChange={(e) => void chooseScheme(e.target.value as SchemeId)}>
          {SCHEMES.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
        </select>
      </Row>
      <Row label="Thema">
        <Seg label="Thema" value={s.ui.theme_mode} onChange={(v) => change({ ui: { theme_mode: v } })} options={[{ value: 0, label: "System" }, { value: 1, label: "Hell" }, { value: 2, label: "Dunkel" }]} />
      </Row>
      <Row label="Blatt">
        <Seg label="Blattfarbe" value={s.ui.paper} onChange={(v) => void setPaperChoice(v)} options={[{ value: 0, label: "Hell" }, { value: 1, label: "Dunkel" }, { value: 2, label: "Wie Oberfläche" }]} />
      </Row>
      <Section>Blatt-Vorlage</Section>
      <SheetThemePicker />
      <Check checked={pref.glow ?? theme.glow.on} onChange={(v) => setSheetPref({ glow: v })} hint="Leichter Schein um Auswahl, Fang-Spur und Fangmarke; nur über dem Blatt, nicht im Druck">Schein (Glow)</Check>
      <Section>Blatt</Section>
      <Row label="Scrollen">
        <Seg label="Scrollen" value={s.ui.scroll} onChange={(v) => change({ ui: { scroll: v } })} options={[{ value: "fliessend", label: "Fliessend" }, { value: "seite", label: "Seite" }]} />
      </Row>
    </>
  );
}
