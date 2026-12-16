// Wahl der Blatt-Design in den Einstellungen: Kacheln mit einem Mini-Bild aus den Farben der Vorlage. Ein Klick gilt sofort
// (Live-Vorschau im Blatt hinter dem Fenster); die Wahl wird im Browserspeicher abgelegt (sheet/sheetThemeStore.ts).

import { Check } from "@phosphor-icons/react";
import { withColors } from "../sheet/sheetColors";
import { useEffect, useRef } from "react";
import { chooseSheetTheme } from "../commands/sheetTheme";
import { effectiveTheme, SHEET_THEMES, useSheetPref, type SheetTheme } from "../sheet";
import { PREVIEW_H, PREVIEW_W, drawThemePreview } from "../sheet/themePreview";
import { useUi } from "../state";

export function ThemeSample({ def, major, glow, every }: { def: SheetTheme; major: boolean; glow: boolean | null; every: number | null }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const cv = ref.current;
    const ctx = cv?.getContext("2d");
    if (!cv || !ctx) return;
    const observer = new ResizeObserver(([entry]) => {
      const pixels = entry.devicePixelContentBoxSize?.[0]?.inlineSize
        ?? Math.round(entry.contentRect.width * window.devicePixelRatio);
      if (!pixels) return;
      cv.width = pixels;
      cv.height = Math.round(pixels * PREVIEW_H / PREVIEW_W);
      drawThemePreview(ctx, def, { major, every, glow, scale: pixels / PREVIEW_W });
    });
    observer.observe(cv, { box: "device-pixel-content-box" });
    return () => observer.disconnect();
  }, [def, major, every, glow]);
  return <canvas ref={ref} style={{ width: "100%", aspectRatio: `${PREVIEW_W} / ${PREVIEW_H}`, display: "block" }} />;
}

function Tile({ def, selected }: { def: SheetTheme; selected: boolean }) {
  const pref = useSheetPref();
  return (
    <button
      type="button"
      role="radio"
      className="sg-tile"
      aria-checked={selected}
      title={def.note}
      onClick={() => chooseSheetTheme(def.id)}
    >
      <ThemeSample def={def} major={pref.major} glow={pref.glow} every={pref.every} />
      <span className="st-tile-name">{def.name}{selected && <Check size={14} weight="bold" aria-hidden />}</span>
      <span className="sg-muted" style={{ fontSize: 11, lineHeight: "14px" }}>{def.note}</span>
    </button>
  );
}

export function SheetThemePicker() {
  const pref = useSheetPref();
  const autoDark = useUi((s) => s.paperDark);
  const cur = effectiveTheme(pref, autoDark).id;
  return (
    <div role="radiogroup" aria-label="Blatt-Design" style={{ display: "grid", gridTemplateColumns: "repeat(3, minmax(0, 1fr))", gap: 10, padding: "0 var(--form-pad)" }}>
      {SHEET_THEMES.map((t) => (
        <Tile key={t.id} def={withColors(t, pref.colors[t.id])} selected={t.id === cur} />
      ))}
    </div>
  );
}
