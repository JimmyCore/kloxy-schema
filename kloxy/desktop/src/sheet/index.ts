// Öffentliche Oberfläche der Blattansicht: was Fenster, Befehle und Prüfstand aus `sheet/` brauchen.
// Alles andere (Overlay, Zeiger, Zwischenspeicher …) ist Innenleben von `SheetController`.

export { SheetController } from "./controller";
export { cloudPath } from "./cloud";
export { checkUi, REV_COLORS, useCheckUi } from "./checkState";
export { decodePage, prepareImages } from "./decode";
export type { Item, PageData } from "./decode";
export { drawItems, LIGHT_LOOK, renderPage } from "./render";
export { contrast, GRAPHIT, BLAUPAUSE, LEITWARTE, PAPIER, PHOSPHOR, FELDBUS, DRACULA, resolveSheetTheme, SHEET_THEMES, themeById, lookOf } from "./sheetTheme";
export type { SheetPalette, SheetTheme } from "./sheetTheme";
export { effectiveTheme, getSheetPref, parsePref, setSheetPref, subscribeSheetPref, useSheetPref } from "./sheetThemeStore";
export type { SheetPref } from "./sheetThemeStore";
