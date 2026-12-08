// Einstellungen des Rasters an einer Stelle: Anzeige, Fang, Weite, Form, Hauptlinien und Pfadeinteilung.
// Gleiche Bedienelemente im Einstellungsfenster (Zeichnen › Raster) und im Raster-Menü der Statusleiste.

import { useEffect, useState } from "react";
import { runCommand } from "../../commands/registry";
import type { Crosshair, GridStyle } from "../../ipc_settings";
import { effectiveTheme, setSheetPref, useSheetPref } from "../../sheet";
import { useUi } from "../../state";
import { Row } from "../PageDialogs";
import { Check, Seg, useSettings } from "./controls";
import { Section } from "./projectUi";

const GRID_STEPS = [0, 2.5, 5, 10, 12.5, 20, 25, 50, 100];
const MIN_STEP = 0.5;
const MAX_STEP = 500;

const fmtPt = (v: number) => String(Math.round(v * 100) / 100).replace(".", ",");

/** Zahl aus einer Eingabe mit Komma oder Punkt; `null`, wenn sie nicht lesbar oder ausserhalb von 0,5 … 500 pt liegt. */
export function parseStep(s: string): number | null {
  const v = parseFloat(s.trim().replace(",", "."));
  return Number.isFinite(v) && v >= MIN_STEP && v <= MAX_STEP ? v : null;
}

/** Teil der Einstellungen: `raster` (Anzeige, Weite, Form), `fang` (Fangen, Radius, Anschlüsse, Fadenkreuz), `spur` (Fang-Spur,
 * Hilfslinien), ohne Angabe alles (Einstellungsfenster). Die Statusleiste zeigt je Feld den passenden Teil. */
export type GridPart = "raster" | "fang" | "spur";

export function GridControls({ part }: { part?: GridPart }) {
  const [s, change] = useSettings();
  const pref = useSheetPref();
  const paperDark = useUi((u) => u.paperDark);
  const showGrid = useUi((u) => u.showGrid);
  const gridSnap = useUi((u) => u.gridSnap);
  const track = useUi((u) => u.track);
  const show = (p: GridPart) => !part || part === p;
  const [custom, setCustom] = useState("");
  const [bad, setBad] = useState(false);
  const [ownWidth, setOwnWidth] = useState(false);
  const grid = s?.sheet.grid ?? 0;
  // das Feld zeigt die gerade geltende Weite, solange man nicht tippt
  useEffect(() => {
    setCustom(grid > 0 ? fmtPt(grid) : "");
    setBad(false);
  }, [grid]);
  if (!s) return <div className="sg-note">Lädt …</div>;
  // F7, F9 und F11 sind Schalter des laufenden Kerns: stimmt der Stand nicht, den Befehl ausführen
  const flag = (id: string, want: boolean, have: boolean) => want !== have && runCommand(id);
  const every = pref.every ?? effectiveTheme(pref, paperDark).grid.every;
  // eigene Weite: gewählt oder eine Weite, die nicht in der Liste steht
  const own = ownWidth || !GRID_STEPS.includes(grid);
  const apply = () => {
    const v = parseStep(custom);
    if (v === null) {
      setBad(true);
      return;
    }
    setBad(false);
    if (v !== grid) change({ sheet: { grid: v } });
  };
  // Abschnittstitel nur im Einstellungsfenster; das Menü der Statusleiste trägt den Titel selbst
  const title = (t: string) => !part && <Section>{t}</Section>;
  return (
    <>
      {show("raster") && (
        <>
          {title("Raster")}
          <Check checked={showGrid} onChange={(v) => flag("view.grid", v, showGrid)}>Raster anzeigen <span className="sg-unit">F7</span></Check>
          <Row label="Weite">
            <select
              className="sg-input"
              value={own ? -1 : grid}
              aria-label="Rasterweite"
              onChange={(e) => {
                const v = parseFloat(e.target.value);
                setOwnWidth(v < 0);
                if (v >= 0) change({ sheet: { grid: v } });
              }}
            >
              {GRID_STEPS.map((g) => (
                <option key={g} value={g}>{g === 0 ? "Wie das Blatt (10 pt)" : `${fmtPt(g)} pt (${fmtPt((g * 25.4) / 72)} mm)`}</option>
              ))}
              <option value={-1}>Eigene …</option>
            </select>
          </Row>
          {own && (
            <Row label="Eigene Weite">
              <div className="sg-inline">
                <input
                  className={`sg-input sg-mono${bad ? " is-error" : ""}`}
                  style={{ width: 80 }}
                  value={custom}
                  placeholder="7,5"
                  title={`${fmtPt(MIN_STEP)} bis ${MAX_STEP} pt`}
                  aria-label="Eigene Rasterweite in Punkt"
                  aria-invalid={bad}
                  inputMode="decimal"
                  onChange={(e) => setCustom(e.target.value)}
                  onBlur={() => custom.trim() && apply()}
                  onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), apply())}
                />
                <span className="sg-unit">pt</span>
              </div>
            </Row>
          )}
          <Row label="Darstellung">
            <Seg<GridStyle> label="Rasterdarstellung" value={s.sheet.grid_style} onChange={(v) => change({ sheet: { grid_style: v } })} options={[{ value: "punkte", label: "Punkte" }, { value: "kreuze", label: "Kreuze" }, { value: "linien", label: "Linien" }]} />
          </Row>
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
          <Row label="Fangradius">
            <div className="sg-inline">
              <Seg<number> label="Fangradius in Bildschirmpixeln" value={s.sheet.snap_radius_px} onChange={(v) => change({ sheet: { snap_radius_px: v } })} options={[{ value: 6, label: "6" }, { value: 8, label: "8" }, { value: 10, label: "10" }, { value: 14, label: "14" }, { value: 20, label: "20" }]} />
              <span className="sg-unit">px</span>
            </div>
          </Row>
          <Row label="Fadenkreuz">
            <Seg<Crosshair> label="Fadenkreuz in den Zeichenwerkzeugen" value={s.sheet.crosshair} onChange={(v) => change({ sheet: { crosshair: v } })} options={[{ value: "klein", label: "Klein" }, { value: "ganz", label: "Ganz" }, { value: "aus", label: "Aus" }]} />
          </Row>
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
          <Check checked={s.sheet.crossing_select} onChange={(v) => change({ sheet: { crossing_select: v } })} hint="Wie AutoCAD: von rechts nach links genügt Berühren">Rahmen von rechts wählt Berührtes</Check>
        </>
      )}
    </>
  );
}
