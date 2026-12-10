// Settings category "Zeichnen": wires, tags on paste, grid.

import { Section } from "../../project/projectUi";
import { Check } from "../controls";
import { GridControls } from "../GridControls";
import type { Settings, SettingsPatch } from "../ipc";

export function DrawCategory({ s, change }: { s: Settings; change: (p: SettingsPatch) => void }) {
  return (
    <>
      <Section>Leitungen</Section>
      <Check checked={s.sheet.auto_dots} onChange={(v) => change({ sheet: { auto_dots: v } })} hint="Endet eine neue Leitung auf einer anderen, wird der Punkt gesetzt">Verbindungspunkte automatisch</Check>
      <Check checked={s.sheet.retag} onChange={(v) => change({ sheet: { retag: v } })} hint="Kopierte Geräte bekommen die nächste freie Nummer (K1 → K2)">Neue Kennzeichen beim Einfügen</Check>
      <GridControls />
    </>
  );
}
