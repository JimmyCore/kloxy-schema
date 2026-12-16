// Look of the sheet view: the settings (grid, crosshair, pins, scrolling) and the page template with its resolved colours.

import type { Crosshair, GridStyle } from "../settings/ipc";
import type { SheetController } from "./controller";
import { lookOf, resolveSheetTheme, type SheetTheme } from "./sheetTheme";
import { readUiFont } from "./theme";

export interface LookSettings {
  gridStyle: GridStyle;
  crosshair?: Crosshair;
  localGrid?: boolean;
  gridStep: number;
  paths: boolean;
  pageScroll: boolean;
  pins?: boolean;
}

export function setLookView(c: SheetController, l: LookSettings) {
  const pins = !!l.pins;
  if (pins !== c.pinsAlways) {
    c.pinsAlways = pins;
    for (const q of c.pages) if (q.data) void c.load(q.info.num, true);
  }
  c.gridStyle = l.gridStyle;
  c.crosshair = l.crosshair ?? c.crosshair;
  c.localGrid = l.localGrid ?? c.localGrid;
  c.gridStep = l.gridStep;
  c.showPaths = l.paths;
  c.pageScroll = l.pageScroll;
  c.dirty = true;
  c.overDirty = true;
  c.kick();
}

/**
 * Sets the page template (colours, grid, guide lines, selection …); redraws at once. If only the major grid or the glow
 * changes, the page images stay in the cache: they show only the page, the viewport grid and pointer effects are separate.
 */
export function setSheetThemeView(c: SheetController, def: SheetTheme, o: { major?: boolean; every?: number | null; glow?: boolean | null }) {
  const next = { major: o.major ?? true, every: o.every ?? null, glow: o.glow ?? null };
  const previous = c.sheetDef;
  const same = def === previous;
  const inkChanged = def.paper !== previous.paper || def.ink !== previous.ink || def.id !== previous.id;
  if (same && next.major === c.themeOpts.major && next.every === c.themeOpts.every && next.glow === c.themeOpts.glow) return;
  c.themeOpts = next;
  c.sheetDef = def;
  c.theme = resolveSheetTheme(def, { ...next, font: readUiFont() });
  if (inkChanged) {
    c.look = lookOf(def);
    c.clearCache();
  }
  c.dirty = true;
  c.overDirty = true;
  c.kick();
}
