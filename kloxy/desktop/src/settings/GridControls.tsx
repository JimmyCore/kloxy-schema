// Shared grid and snap controls for the settings window and status bar.

import { NumberRow } from "./NumberRow";
import { runCommand } from "../commands/registry";
import { ChoiceRow } from "./ChoiceRow";
import { effectiveTheme, setSheetPref, useSheetPref } from "../sheet";
import { useUi } from "../state";
import { Row } from "../project/PageDialogs";
import { Check, Seg, useSettings } from "./controls";
import { Section } from "../project/projectUi";

/** The status bar opens one part; the settings window shows all three. */
export type GridPart = "raster" | "fang" | "spur";

export function GridControls({ part }: { part?: GridPart }) {
  const [s, change] = useSettings();
  const pref = useSheetPref();
  const paperDark = useUi((u) => u.paperDark);
  const showGrid = useUi((u) => u.showGrid);
  const gridSnap = useUi((u) => u.gridSnap);
  const track = useUi((u) => u.track);
  const show = (p: GridPart) => !part || part === p;
  if (!s) return <div className="sg-note">Lädt …</div>;
  // Toggle live core switches only if their current state differs.
  const flag = (id: string, want: boolean, have: boolean) => want !== have && runCommand(id);
  const every = pref.every ?? effectiveTheme(pref, paperDark).grid.every;
  // The status bar supplies its own section title.
  const title = (t: string) => !part && <Section>{t}</Section>;
  return (
    <>
      {show("raster") && (
        <>
          {title("Raster")}
          <Check checked={showGrid} onChange={(v) => flag("view.grid", v, showGrid)}>Raster anzeigen <span className="sg-unit">F7</span></Check>
          <NumberRow setting={s.numbers["sheet.grid"]} value={s.sheet.grid} onChange={(grid) => change({ sheet: { grid } })}
            presetDetail={(pt) => ` (${Number(((pt * 25.4) / 72).toFixed(2)).toString().replace(".", ",")} mm)`} />
          <ChoiceRow setting={s.choices["sheet.grid_style"]} value={s.sheet.grid_style} onChange={(grid_style) => change({ sheet: { grid_style } })} />
          <Row label="Hauptlinie alle">
            <Seg<number> label="Hauptlinie alle n Linien" value={pref.major ? every : 0} onChange={(v) => (v === 0 ? setSheetPref({ major: false }) : setSheetPref({ major: true, every: v }))} options={[{ value: 0, label: "Aus" }, { value: 2, label: "2" }, { value: 4, label: "4" }, { value: 5, label: "5" }, { value: 10, label: "10" }]} />
          </Row>
          <Check checked={s.sheet.local_grid} onChange={(v) => change({ sheet: { local_grid: v } })} hint="Rasterpunkte am Fadenkreuz, auch wenn das Raster aus ist">Raster-Fleck am Zeiger</Check>
          <Check checked={s.sheet.show_paths} onChange={(v) => change({ sheet: { show_paths: v } })} hint="Spalten des Formulars als gestrichelte Hilfslinien im Rahmen">Pfadeinteilung anzeigen</Check>
        </>
      )}
      {show("fang") && (
        <>
          {title("Fang")}
          <Check checked={gridSnap} onChange={(v) => flag("view.snap", v, gridSnap)}>Am Raster fangen <span className="sg-unit">F9</span></Check>
          <Check checked={s.sheet.pin_snap} onChange={(v) => change({ sheet: { pin_snap: v } })} hint="An den Anschlüssen der Geräte fangen; aus: nur Raster, Leitungsenden und Punkte">An Anschlüssen fangen</Check>
          <NumberRow setting={s.numbers["sheet.snap_radius_px"]} value={s.sheet.snap_radius_px}
            onChange={(snap_radius_px) => change({ sheet: { snap_radius_px } })} />
          <ChoiceRow setting={s.choices["sheet.crosshair"]} value={s.sheet.crosshair} onChange={(crosshair) => change({ sheet: { crosshair } })} />
        </>
      )}
      {show("spur") && (
        <>
          {title("Spur und Ausrichten")}
          <Check checked={track} onChange={(v) => flag("view.track", v, track)}>Fang-Spur <span className="sg-unit">F11</span></Check>
          <Check checked={s.sheet.align_guides} onChange={(v) => change({ sheet: { align_guides: v } })} hint="Gleiche Höhe, Flucht oder Pfadmitte beim Setzen und Verschieben">Hilfslinien zum Ausrichten</Check>
        </>
      )}
      {!part && (
        <>
          {title("Auswahl")}
          <Check checked={s.sheet.crossing_select} onChange={(v) => change({ sheet: { crossing_select: v } })} hint="Ein Rahmen von rechts nach links wählt auch, was er nur berührt">Kreuzende Auswahl von rechts nach links</Check>
        </>
      )}
    </>
  );
}
