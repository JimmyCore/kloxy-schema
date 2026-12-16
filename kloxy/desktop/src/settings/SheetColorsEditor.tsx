import { ArrowCounterClockwise } from "@phosphor-icons/react";
import { useState } from "react";
import { baseTheme, setSheetPref, useSheetPref } from "../sheet/sheetThemeStore";
import { colorFields, colorKeys, isHex, updateColor, withColors, type ColorKey, type TemplateColors } from "../sheet/sheetColors";
import { contrast, hexRgb, SHEET_THEMES, themeById } from "../sheet/sheetTheme";
import { useUi } from "../state";
import { ThemeSample } from "./SheetThemePicker";
import { sameValue } from "./windowLogic";

export type ColorDraft = { colors: TemplateColors; set: (colors: TemplateColors) => void };

/** The editor keeps edits across settings pages, but not beyond a discarded settings window. */
export function useColorDraft() {
  const saved = useSheetPref().colors;
  const [draft, setDraft] = useState<TemplateColors | null>(null);
  const dirty = draft !== null && !sameValue(draft, saved);
  const save = () => {
    if (dirty) setSheetPref({ colors: draft });
    setDraft(null);
  };
  return { dirty, save, editor: { colors: draft ?? saved, set: setDraft } };
}

function ColorField({ field, value, changed, change }: {
  field: ColorKey;
  value: string;
  changed: boolean;
  change: (value: string | null) => void;
}) {
  const label = colorFields[field].label;
  const [input, setInput] = useState<string | null>(null);
  return (
    <div className="st-color-field">
      <label htmlFor={`tone-${field}`}>{label}</label>
      <div className="st-color-input">
        <input type="color" id={`tone-${field}`} value={value} onChange={(e) => change(e.target.value)} />
        <input type="text" aria-label={`${label} als Hexwert`} spellCheck={false} maxLength={7}
          value={input ?? value.toUpperCase()} onBlur={() => setInput(null)}
          onChange={(e) => {
            const raw = e.target.value;
            setInput(raw);
            const hex = raw.startsWith("#") ? raw : "#" + raw;
            if (isHex(hex)) change(hex);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") e.currentTarget.blur();
            if (e.key === "Escape") { e.stopPropagation(); e.currentTarget.blur(); }
          }} />
      </div>
      <button type="button" className="st-icon" disabled={!changed} title="Vorlagenfarbe verwenden"
        aria-label={`${label} zurücksetzen`} onClick={() => change(null)}>
        <ArrowCounterClockwise size={14} />
      </button>
    </div>
  );
}

export function SheetColorsEditor({ colors, set }: ColorDraft) {
  const pref = useSheetPref();
  const active = baseTheme(pref, useUi((s) => s.paperDark));
  const [id, setId] = useState(active.id);
  const base = themeById(id) ?? active;
  const theme = withColors(base, colors[id]);
  const lowContrast = contrast(hexRgb(theme.paper), hexRgb(theme.ink)) < 3;
  const groups = [...new Set(colorKeys.map((key) => colorFields[key].group))];
  const reset = () => {
    const next = { ...colors };
    delete next[id];
    set(next);
  };
  return (
    <div className="st-colors">
      <div className="st-color-preview">
        <div className="st-color-sample" style={{ background: theme.backdrop, color: theme.label }}>
          <span>{theme.name}</span>
          <div style={{ border: `1px solid ${theme.frame}` }}>
            <ThemeSample def={theme} major={pref.major} glow={pref.glow} every={pref.every} />
          </div>
        </div>
        <div className="st-color-source">
          <label htmlFor="sheet-color-template">Blattvorlage bearbeiten</label>
          <select className="sg-input" value={id} id="sheet-color-template" onChange={(event) => setId(event.target.value)}>
            {SHEET_THEMES.map((t) => <option key={t.id} value={t.id}>{t.name}{t.id === active.id ? " · aktiv" : ""}</option>)}
          </select>
          <span className="sg-muted">Nur für die Anzeige. Dokument und Druck bleiben unverändert.</span>
          <button className="st-link" type="button" disabled={!colors[id]} onClick={reset}>Vorlagenfarben wiederherstellen</button>
          {lowContrast && <span className="st-contrast" role="status">Geringer Kontrast zwischen Linien und Papier.</span>}
        </div>
      </div>
      {groups.map((group) => (
        <section className="st-color-section" key={group}>
          <div className="st-sec">{group}</div>
          <div className="st-color-grid">
            {colorKeys.filter((key) => colorFields[key].group === group).map((key) => (
              <ColorField key={key} field={key} value={colorFields[key].read(theme)} changed={!!colors[id]?.[key]}
                change={(v) => set(updateColor(colors, id, key, v))} />
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}
