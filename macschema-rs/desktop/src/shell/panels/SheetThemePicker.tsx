// Wahl der Blatt-Vorlage in den Einstellungen: Kacheln mit einem Mini-Bild aus den Farben der Vorlage. Ein Klick gilt sofort
// (Live-Vorschau im Blatt hinter dem Fenster); die Wahl wird im Browserspeicher abgelegt (sheet/sheetThemeStore.ts).

import { useEffect, useRef } from "react";
import { chooseSheetTheme } from "../../commands/sheetTheme";
import { effectiveTheme, SHEET_THEMES, useSheetPref, type SheetTheme } from "../../sheet";
import { PREVIEW_H, PREVIEW_W, drawThemePreview } from "../../sheet/themePreview";
import { useUi } from "../../state";

function Tile({ def, selected, major, glow }: { def: SheetTheme; selected: boolean; major: boolean; glow: boolean | null }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const cv = ref.current;
    const ctx = cv?.getContext("2d");
    if (!cv || !ctx) return;
    const k = Math.max(2, Math.ceil(window.devicePixelRatio || 1));
    cv.width = PREVIEW_W * k;
    cv.height = PREVIEW_H * k;
    drawThemePreview(ctx, def, { major, glow, scale: k });
  }, [def, major, glow]);
  return (
    <button
      type="button"
      role="radio"
      className="sg-tile"
      aria-checked={selected}
      title={def.note}
      onClick={() => chooseSheetTheme(def.id)}
      style={{ all: "unset", boxSizing: "border-box", display: "grid", gap: 4, padding: 4, cursor: "pointer", borderRadius: "var(--radius-1)", boxShadow: selected ? "inset 0 0 0 2px var(--select)" : "inset 0 0 0 1px var(--line)" }}
    >
      <canvas ref={ref} style={{ width: "100%", aspectRatio: `${PREVIEW_W} / ${PREVIEW_H}`, display: "block" }} />
      <span style={{ lineHeight: "16px" }}>{def.name}</span>
      <span className="sg-muted" style={{ fontSize: 11, lineHeight: "14px" }}>{def.note}</span>
    </button>
  );
}

export function SheetThemePicker() {
  const pref = useSheetPref();
  const autoDark = useUi((s) => s.paperDark);
  const cur = effectiveTheme(pref, autoDark).id;
  return (
    <div role="radiogroup" aria-label="Blatt-Vorlage" style={{ display: "grid", gridTemplateColumns: "repeat(3, minmax(0, 1fr))", gap: 10, padding: "0 var(--form-pad)" }}>
      {SHEET_THEMES.map((t) => (
        <Tile key={t.id} def={t} selected={t.id === cur} major={pref.major} glow={pref.glow} />
      ))}
    </div>
  );
}
