// Command register: ribbon, command line, keys and the AI call the same commands.
// The register lives in the frontend; commands the core runs go through `core.exec` (same ids).

import { drawingQueue } from "../sheet/inputQueue";
import { open } from "@tauri-apps/plugin-dialog";
import { core, type CommandOut } from "../ipc";
import { applyFlags, refreshSheets, setPanels, store, view } from "../state";
import { selectionPatch } from "../selection";
import { closeSheetTab, detachAtCursor, lastList, openListSheetTab, openSheetTab, stepSheetTab } from "../shell/sheetTabs";
import { editorTarget, listFor, LISTS, type ListKind } from "../lists/listKinds";
import { MENUS } from "../shell/ribbonLayout";
import { proj } from "../project/ipc";
import { applyPages, openDocument } from "./open";
import { checkForm, importFrame, openForm } from "../project/dialogs/FormDialogs";
import { saveAs } from "./saveas";
import { askGate, GATE_MARK, plain as plainGate } from "./gate";
import { focusChat } from "../ai/Chat";
import { syncAi } from "../ai/sync";
import { exportDxf, exportPdf, printPdf } from "./output";
import { refreshProject } from "../project/sync";
import { projectCreate, projectJoin } from "../project/solutionCommands";
import { loadSymbol } from "../symbols/SymbolPicker";
import { quickInsertOrExplorer } from "../symbols/QuickInsert";
import { openPanel } from "../shell/panels/index";
import { openSettings } from "../settings/openSettings";
import { openCurrentPageProps, savePageTemplate } from "../plant/StructurePanels";
import { firstLastPage, pasteAtPointer, renameSelection, takeGoto } from "./edit";
import { areaCheck, exportRevPdf, exportSvg, runDevices, runPipes, runStd, runTexts, simReset, toggleRevMarks, toggleSim } from "./check";
import { checkUi, effectiveTheme, getSheetPref, SHEET_THEMES } from "../sheet";
import { getSettings, togglePaper, togglePaths } from "./settings";
import { remote } from "../dock/bridge";
import { IS_PANEL } from "../dock/win";
import { resetLayout, showTab, toggleChatFloat } from "../dock/actions";
import { isFloat, zoneOfTab } from "../dock/model";
import { dock } from "../dock/store";
import { chooseSheetTheme, currentSheetThemeId, cycleSheetTheme } from "./sheetTheme";
import { chooseScheme, currentScheme, cycleScheme, SCHEMES } from "./scheme";
import { openTypical } from "../settings/SettingsPanels";
import { openSymbolImport } from "../symbols/SymbolIoPanels";

export interface Command {
  id: string;
  /** name in the ribbon and in tooltips */
  label: string;
  /** name in the command line (AutoCAD spelling) */
  cmd: string;
  /** short command for the command line */
  alias?: string;
  /** shortcut to show */
  keys?: string;
  desc?: string;
  /** not yet in the new core: hint when the command comes */
  stage?: string;
  run?: () => void;
  /** toggle: on or off */
  on?: () => boolean;
  /** runs in the core and reports its result itself */
  kernel?: boolean;
  /** sets its message itself */
  own?: boolean;
}

/** Asks for a folder, then the core writes every template of the company there as a MacSchema page. */
async function exportTemplates() {
  try {
    const picked = await open({ directory: true, multiple: false, title: "Zielordner für die Blattvorlagen (MacSchema)" });
    if (!picked || Array.isArray(picked)) return;
    await execKernel("tpl.export", `ziel=${picked}`);
  } catch (e) {
    store.set({ message: String(e) });
  }
}

const T2 = "T2 (Werkzeuge im Kern)";
const T4 = "T4 (Zeichnen)";
const T6 = "T6 (Prinzip → Elektro)";

const sheet = () => view.sheet;

/** Symbol tool: rotate or mirror in the core, then report the pointer again (plan and ghost follow at once). */
async function turnPlace(id: string) {
  await execKernel(id);
  view.sheet?.resendPointer();
}

/** Opens the list of the current list sheet as a grid, else the list opened last. */
async function openCurrentList() {
  const page = store.get().page;
  const ov = page ? await proj.listOverview().catch(() => null) : null;
  openListSheetTab(listFor(ov?.sheets.find((s) => s.page === page)?.kind, lastList));
}

/** "Nur Blatt": if anything is still open, close everything (the ribbon too); else open everything again. */
function focusSheetOnly() {
  const s = store.get();
  const open = !(s.leftOpen || s.rightOpen || s.bottomOpen || s.ribbonOpen);
  setPanels({ leftOpen: open, rightOpen: open, bottomOpen: open });
  store.set({ ribbonOpen: open });
}

export const COMMANDS: Command[] = [
  // File
  { id: "file.new", label: "Neu", cmd: "NEU", keys: "Strg+N", desc: "Neues Schema oder Projekt erstellen", own: true, run: () => store.set({ dialog: "project-new" }) },
  { id: "file.open", label: "Öffnen", cmd: "ÖFFNEN", keys: "Strg+O", desc: "Schema öffnen (Ordner .ewf oder .kxs)", own: true, run: () => void openDocument() },
  { id: "file.save", label: "Speichern", cmd: "SPEICHERN", keys: "Strg+S", stage: T4 },
  { id: "file.saveas", label: "Speichern unter", cmd: "SPEICHERNUNTER", keys: "Strg+Umschalt+S", desc: "Kopie des Schemas unter neuem Namen speichern; die Kopie wird das offene Schema", own: true, run: () => void saveAs() },
  { id: "file.print", label: "Drucken", cmd: "DRUCKEN", keys: "Strg+P", desc: "Alle Blätter: PDF im Standardprogramm öffnen", own: true, run: () => void printPdf(true) },
  { id: "file.pdf", label: "PDF", cmd: "PDF", keys: "Strg+E", desc: "Alle Blätter als PDF", own: true, run: () => void exportPdf(true) },
  { id: "file.pdf1", label: "Blatt als PDF", cmd: "PDFBLATT", desc: "Das Blatt in der Mitte der Ansicht als PDF", own: true, run: () => void exportPdf(false) },
  { id: "file.tokloxy", label: "In KXS umwandeln", cmd: "INKLOXY", desc: "Meldet, ob das Schema schon ein KXS-Schema ist (jedes Projekt öffnet als KXS)", stage: T4 },
  { id: "file.dxf", label: "DXF", cmd: "DXF", desc: "Blatt als DXF (R12, mm)", own: true, run: () => void exportDxf() },
  { id: "edit.undo", label: "Rückgängig", cmd: "ZURÜCK", alias: "Z", keys: "Strg+Z", stage: T4 },
  { id: "edit.redo", label: "Wiederholen", cmd: "WIEDERHOLEN", keys: "Strg+Y", stage: T4 },
  // Draw
  { id: "tool.select", label: "Auswahl", cmd: "AUSWAHL", keys: "Esc", desc: "Wählen und ziehen; Leitungen folgen", run: () => store.set({ message: "Auswahl" }), on: () => true },
  { id: "tool.line", label: "Leitung", cmd: "LEITUNG", alias: "L", desc: "Leitung zeichnen (Modus in der Statusleiste)", stage: T2 },
  { id: "tool.symbol", label: "Symbol", cmd: "SYMBOL", alias: "S", keys: "Einfg", desc: "Über dem Blatt: Suchfenster am Zeiger, sonst Symbol-Explorer; Enter oder Klick wählt, der nächste Klick setzt", own: true, run: () => quickInsertOrExplorer(), on: () => store.get().tool === "place" },
  { id: "tool.symbol.cursor", label: "Symbol am Cursor", cmd: "SYMBOLCURSOR", alias: "SC", desc: "Kleiner Symbol-Wähler am Zeiger (ohne linke Spalte)", own: true, run: () => store.set({ picker: true, message: "SYMBOL Symbol wählen: tippen, Pfeiltasten, Enter" }) },
  { id: "tool.place", label: "Symbol setzen", cmd: "SYMBOLSETZEN", stage: T4 },
  { id: "tool.place.rotate", label: "Symbol drehen", cmd: "SYMBOLDREHEN", keys: "R", desc: "Das schwebende Symbol vor dem Setzen um 90° drehen", own: true, run: () => void turnPlace("tool.place.rotate") },
  { id: "tool.place.mirror", label: "Symbol spiegeln", cmd: "SYMBOLSPIEGELN", keys: "Umschalt+R", desc: "Das schwebende Symbol vor dem Setzen links/rechts spiegeln", own: true, run: () => void turnPlace("tool.place.mirror") },
  { id: "tool.place.variant", label: "Nächste Variante", cmd: "VARIANTE", keys: "Tab", desc: "Das schwebende Symbol gegen die nächste Variante seiner Familie tauschen (Schütz -10 → -11)", own: true, run: () => void turnPlace("tool.place.variant") },
  { id: "tool.place.variant.back", label: "Vorige Variante", cmd: "VARIANTEZURÜCK", keys: "Umschalt+Tab", desc: "Das schwebende Symbol gegen die vorige Variante seiner Familie tauschen", own: true, run: () => void turnPlace("tool.place.variant.back") },
  { id: "tool.feeder", label: "Feldabgang", cmd: "FELDABGANG", alias: "FA", desc: "Klemmen, Kabel und Feldgerät setzen (Gerät in „Zu platzieren“ wählen)", stage: T6, on: () => store.get().tool === "feeder" },
  { id: "dev.tag", label: "Kennzeichen ändern", cmd: "KENNZEICHEN", stage: T4 },
  { id: "dev.foreign", label: "Fremdlieferung", cmd: "FREMDLIEFERUNG", desc: "Das gewählte Gerät liefern andere: geprüft wird nur, was gezeichnet ist, nicht in der Stückliste", stage: T4 },
  { id: "dev.option", label: "Geräteoption", cmd: "GERÄTEOPTION", desc: "Option des Gerätetyps wählen oder abwählen (z. B. Störmeldung): ihre Anschlüsse gehören dann zum Gerät", stage: T4 },
  { id: "dev.addon", label: "Anbauteil", cmd: "ANBAUTEIL", desc: "Anbauteil aus dem Firmenkatalog an das gewählte Gerät setzen (z. B. Hilfsschalter) oder mit „weg“ entfernen: seine Kontakte gehören dann zum Gerät", stage: T4 },
  { id: "dev.seat", label: "Steckplatz", cmd: "STECKPLATZ", desc: "Das gewählte Gerät in einen Steckplatz eines Trägers stecken (z. B. -A1 3) oder mit „weg“ herausnehmen; geprüft werden Kartenart und Busstrom", stage: T4 },
  { id: "dev.link", label: "Mit Gerät verknüpfen", cmd: "VERKNÜPFEN", desc: "Die gewählten Symbole werden Teil eines Geräts: weitere Klemme zur Leiste, Kontakt zur Spule, ohne Angabe das naheliegende Gerät", stage: T4 },
  { id: "dev.view", label: "Anschluss zeigen", cmd: "ANSCHLUSSZEIGEN", desc: "Weitere Anschlüsse des gewählten Geräts als Geräteklemmen setzen, einer pro Klick", stage: T4 },
  { id: "dev.frame", label: "Gerät umrahmen", cmd: "UMRAHMEN", desc: "Gestrichelter Rahmen um die gewählten Symbole eines Geräts, sein Kennzeichen einmal oben links", stage: T4 },
  { id: "auto.page", label: "Alles anschliessen", cmd: "ALLESANSCHLIESSEN", keys: "Strg+Umschalt+W", desc: "Gerade Verbindungen für alle freien Anschlüsse des Blatts vorschlagen (auch als Abzweig auf eine Schiene); Enter zieht sie, Esc verwirft" },
  { id: "auto.accept", label: "Verbindungen ziehen", cmd: "AUTOVERBINDEN", desc: "Die vorgeschlagenen Leitungen nach Verschieben oder Setzen ziehen (Enter)" },
  { id: "tool.point", label: "Punkt", cmd: "PUNKT", alias: "P", desc: "Verbindungspunkt", stage: T2 },
  { id: "tool.text", label: "Text", cmd: "TEXT", alias: "T", desc: "Stelle klicken, Text eingeben", stage: T2 },
  { id: "tool.shapes", label: "Formen", cmd: "FORMEN", alias: "R", desc: "Rechteck zeichnen; weitere Formen über die Befehlszeile (OVAL, BOGEN, VIELECK, KURVE, PFEIL, RUNDECK)", stage: T2 },
  { id: "tool.rect", label: "Rechteck", cmd: "RECHTECK", stage: T2 },
  { id: "tool.rrect", label: "Rundeck", cmd: "RUNDECK", stage: T2 },
  { id: "tool.oval", label: "Oval", cmd: "OVAL", stage: T2 },
  { id: "tool.arc", label: "Bogen", cmd: "BOGEN", desc: "Viertelkreis von Punkt zu Punkt", stage: T2 },
  { id: "tool.poly", label: "Vieleck", cmd: "VIELECK", desc: "Punkte klicken; Doppelklick, Enter oder Rechtsklick beendet", stage: T2 },
  { id: "tool.curve", label: "Kurve", cmd: "KURVE", desc: "Glatte Kurve durch die Punkte", stage: T2 },
  { id: "tool.arrow", label: "Pfeillinie", cmd: "PFEIL", stage: T2 },
  { id: "tool.terminal", label: "Klemmen", cmd: "KLEMME", alias: "X", desc: "Leiste wählen (Enter: die zuletzt gewählte), dann Klemmen auf Leitungen setzen; Umschalt+Klick beginnt eine neue Leiste", own: true, run: () => store.set({ dialog: "choose", choice: { title: "Klemmenleiste", cmd: "tool.terminal", kind: "termstrip", search: true } }) },
  { id: "tool.multi", label: "Mehrfachleitung", cmd: "MEHRFACH", alias: "MF", desc: "Anschlüsse mit einem Rahmen markieren, dann laufen alle Leitungen parallel zum Ziel", stage: T2 },
  // Insert
  { id: "insert.net", label: "Netz", cmd: "NETZ", desc: "Netzschienen L1–PE", own: true, run: () => store.set({ dialog: "choose", choice: { title: "Netz setzen", cmd: "insert.net", kind: "net" } }) },
  { id: "insert.kit", label: "Paket", cmd: "PAKET", desc: "Motorabgang, Abgang 1~/3~, Heizung", own: true, run: () => store.set({ dialog: "choose", choice: { title: "Paket setzen", cmd: "insert.kit", kind: "kit" } }) },
  { id: "insert.feeder", label: "Feldabgang", cmd: "FELDABGANG", desc: "Feldabgang aus dem Prinzipschema: Feldgerät in „Zu platzieren“ wählen", own: true, run: () => { showTab("platz"); store.set({ message: "Feldabgang: das Feldgerät in „Zu platzieren“ wählen." }); } },
  { id: "insert.macro", label: "Makro", cmd: "MAKRO", own: true, run: () => store.set({ dialog: "choose", choice: { title: "Makro einfügen", cmd: "insert.macro", kind: "macro" } }) },
  { id: "insert.date", label: "Datum", cmd: "DATUM", stage: T4 },
  // Modify
  { id: "mod.move", label: "Verschieben", cmd: "SCHIEBEN", alias: "M", desc: "Basispunkt und Ziel (Ziehen mit der Maus geht schon)", stage: T2 },
  { id: "mod.copy", label: "Kopieren", cmd: "KOPIEREN", alias: "K", keys: "Strg+D", stage: T2 },
  { id: "mod.rotate", label: "Drehen", cmd: "DREHEN", keys: "Strg+R", desc: "Auswahl um 90° nach rechts drehen", stage: T2 },
  { id: "mod.mirror", label: "Spiegeln", cmd: "SPIEGELN", desc: "Auswahl waagrecht spiegeln", stage: T2 },
  { id: "mod.array", label: "Reihe", cmd: "REIHE", keys: "Strg+Umschalt+D", desc: "Auswahl mehrfach im gleichen Abstand einfügen: Zeiger wegziehen, Zahl tippen, Klick", stage: T2 },
  { id: "mod.redraw", label: "Grafik wechseln", cmd: "GRAFIKWECHSEL", desc: "Grafik bei unveränderten Anschlüssen und gleicher Gerätekennung wechseln", own: true, run: () => store.set({ dialog: "choose", choice: { title: "Gerätegrafik wechseln", cmd: "mod.redraw", kind: "redraw", search: true } }) },
  { id: "mod.swap", label: "Tauschen", cmd: "TAUSCHEN", alias: "W", desc: "Symbol tauschen, Kennzeichen bleibt", own: true, run: () => store.set({ dialog: "choose", choice: { title: "Gerät tauschen", cmd: "mod.swap", kind: "swap", search: true } }) },
  { id: "mod.delete", label: "Löschen", cmd: "LÖSCHEN", keys: "Entf", stage: T4 },
  // Arrange
  { id: "arr.connect", label: "Verbinden", cmd: "VERBINDEN", alias: "C", desc: "Zwei gewählte Dinge verbinden (Leitung und Klemme, zwei Geräte …); sonst Verbindungen in gerader Flucht vorschlagen – Enter zieht sie, Esc verwirft", stage: T2 },
  { id: "arr.wires", label: "Leitungen ordnen", cmd: "LEITUNGENORDNEN", stage: T2 },
  { id: "arr.scale", label: "Grösse", cmd: "GRÖSSE", desc: "Gewählte Geräte in der nächsten Grösse des Symbols zeichnen (50, 100, 150, 200 %)", stage: T2 },
  { id: "arr.scale.default", label: "Standardgrösse", cmd: "STANDARDGRÖSSE", desc: "Gewählte Geräte in der Grösse zeichnen, die der Firmenstandard für ihre Rolle vorgibt", stage: T2 },
  { id: "mod.protect", label: "Sperren", cmd: "SPERREN", keys: "Strg+Umschalt+L", desc: "Auswahl sperren (nicht mehr wählbar, verschiebbar, löschbar); ohne Auswahl das zuletzt angeklickte gesperrte Objekt freigeben" },
  { id: "mod.lock", label: "Sperren", cmd: "SPERRE" },
  { id: "mod.unlock", label: "Entsperren", cmd: "ENTSPERREN", desc: "Zuletzt angeklicktes gesperrtes Objekt (oder die Auswahl) freigeben" },
  { id: "mod.unlock.page", label: "Alle frei", cmd: "ALLEENTSPERREN", desc: "Alle Sperren dieses Blatts aufheben" },
  { id: "arr.devices", label: "Geräte ordnen", cmd: "GERÄTEORDNEN", stage: T2 },
  { id: "arr.grid", label: "Am Raster", cmd: "AMRASTER", stage: T2 },
  { id: "align.left", label: "Linke Kanten bündig", cmd: "AUSRICHTENLINKS", stage: T2 },
  { id: "align.hcenter", label: "Mittig senkrecht", cmd: "AUSRICHTENMITTE", stage: T2 },
  { id: "align.right", label: "Rechte Kanten bündig", cmd: "AUSRICHTENRECHTS", stage: T2 },
  { id: "align.hdist", label: "Waagrecht verteilen", cmd: "VERTEILENX", stage: T2 },
  { id: "align.top", label: "Oberkanten bündig", cmd: "AUSRICHTENOBEN", stage: T2 },
  { id: "align.vcenter", label: "Mittig waagrecht", cmd: "AUSRICHTENMITTEV", stage: T2 },
  { id: "align.bottom", label: "Unterkanten bündig", cmd: "AUSRICHTENUNTEN", stage: T2 },
  { id: "align.vdist", label: "Senkrecht verteilen", cmd: "VERTEILENY", stage: T2 },
  // Terminals and cables (electrical)
  { id: "term.number", label: "Leiste nummerieren", cmd: "KLEMMENNUMMERIEREN", own: true, run: () => store.set({ dialog: "form", form: { title: "Leiste nummerieren", cmd: "term.number", action: "Nummerieren", hint: "Klemmen von oben nach unten und links nach rechts durchzählen.", fields: [{ key: "leiste", label: "Leiste", kind: "select", value: "", choices: "strip" }, { key: "start", label: "Erste Nummer", kind: "number", value: "1" }, { key: "nur", label: "Nur Nummern", kind: "check", value: "" }, { key: "reserve", label: "Reservesymbol", kind: "text", value: "" }] } }) },
  { id: "term.plan", label: "Klemmenplan aufbauen", cmd: "KLEMMENPLAN", stage: T4 },
  { id: "term.breaks", label: "Abbruchstellen", cmd: "ABBRUCHSTELLEN", stage: T4 },
  { id: "term.standard", label: "Klemmen auf Firmenstandard", cmd: "KLEMMENSTANDARD", stage: T4 },
  { id: "cable.cable", label: "Kabel", cmd: "KABEL", stage: T4 },
  { id: "cable.number", label: "Kabel nummerieren", cmd: "KABELNUMMERIEREN", own: true, run: () => store.set({ dialog: "form", form: { title: "Kabel nummerieren", cmd: "cable.number", action: "Nummerieren", hint: "Adern der Kabel durchzählen.", fields: [{ key: "kabel", label: "Kabel", kind: "select", value: "", choices: "cable" }, { key: "start", label: "Erste Nummer", kind: "number", value: "1" }, { key: "nur", label: "Nur Nummern", kind: "check", value: "" }, { key: "reserve", label: "Reservesymbol", kind: "text", value: "" }] } }) },
  { id: "cable.wirenums", label: "Leiternummern", cmd: "LEITERNUMMERN", own: true, run: () => store.set({ dialog: "form", form: { title: "Leiternummern", cmd: "cable.wirenums", action: "Ausführen", hint: "Nummern als Texte neben die Leitungen schreiben; alte Nummern werden ersetzt.", fields: [{ key: "aktion", label: "Aktion", kind: "select", value: "setzen", options: ["setzen", "entfernen"], bare: true }, { key: "vorsatz", label: "Vorsatz", kind: "text", value: "" }, { key: "start", label: "Erste Nummer", kind: "number", value: "1" }, { key: "namen", label: "Benannte Potentiale behalten ihren Namen", kind: "check", value: "ja" }] } }) },
  // Principle
  { id: "pr.aggregate", label: "Aggregat", cmd: "AGGREGAT", desc: "Aggregat aus dem Katalog", own: true, run: () => openPanel("pr.aggregate") },
  { id: "pr.pipe", label: "Rohr", cmd: "ROHR", desc: "Rohr im Stil eines Mediums zeichnen: Anfang und Ende klicken", own: true, run: () => openPanel("pr.pipe"), on: () => store.get().tool === "pipe" },
  { id: "pr.datapoint", label: "Datenpunkt", cmd: "DATENPUNKT", desc: "Datenpunkte am gewählten Prinzip-Symbol zeigen oder ausblenden", own: true, run: () => openPanel("pr.datapoint") },
  { id: "pr.catalog", label: "Katalog", cmd: "KATALOG", desc: "Aggregattypen und Produkte ansehen und suchen", own: true, run: () => openPanel("pr.catalog") },
  { id: "pr.reconcile", label: "Abgleich", cmd: "ABGLEICH", desc: "Prinzip ↔ Stromlauf", own: true, run: () => openPanel("pr.reconcile") },
  // PLC I/O
  { id: "io.module", label: "Modul", cmd: "MODUL", desc: "Steuergeräte (E/A-Module) festlegen und ihre Kanäle ansehen", own: true, run: () => openPanel("io.module") },
  { id: "io.assign", label: "Kanal zuweisen", cmd: "KANAL", own: true, run: () => openPanel("io.assign") },
  { id: "io.sheets", label: "E/A-Blätter", cmd: "EABLAETTER", desc: "E/A-Liste als Listenblätter schreiben", own: true, run: () => openPanel("io.sheets") },
  { id: "io.excel", label: "Excel", cmd: "EAEXCEL", desc: "E/A-Liste als Excel", own: true, run: () => openPanel("io.excel") },
  { id: "plc.cardsearch", label: "Karte", cmd: "SPSKARTE", desc: "SPS-Karte aus dem Katalog suchen und ins Blatt setzen (Reiter „SPS“); die Station entsteht von selbst", own: true, run: () => { showTab("steuerung", { focus: true }); setTimeout(() => document.querySelector<HTMLInputElement>(".sps-search input")?.focus(), 60); } },
  { id: "plc.pick", label: "Kanal wählen", cmd: "SPSKANAL", desc: "Kanal für die gewählte SPS-Kanal-Box aus allen Karten wählen (auch Doppelklick auf die Box)", own: true, run: () => void import("../plc/PlcPick").then((m) => m.openPick()) },
  { id: "plc.refresh", label: "Nachführen", cmd: "SPSNACHFUEHREN", desc: "Alle SPS-Symbole im Schema nach den Daten nachführen (Texte, Klemmen, Verweise)" },
  // Page
  { id: "sheet.new", label: "Neues Blatt", cmd: "BLATTNEU", own: true, run: () => store.set({ dialog: "page-new" }) },
  { id: "sheet.insert", label: "Einsetzen", cmd: "BLATTEINSETZEN", desc: "Blatt aus einem anderen Schema", own: true, run: () => store.set({ dialog: "page-insert" }) },
  { id: "sheet.form", label: "Formular wechseln", cmd: "FORMULARWECHSELN", desc: "Blätter auf ein anderes Formular setzen: Rahmen, Schriftfeld und Pfade; Geräte und Verweise folgen", own: true, run: () => store.set({ dialog: "page-form", dialogPage: store.get().page }) },
  { id: "form.open", label: "Formular öffnen", cmd: "FORMULAROEFFNEN", desc: "Formulardatei (.ewp) zum Bearbeiten öffnen", own: true, run: () => void openForm() },
  { id: "form.new", label: "Neues Formular", cmd: "FORMULARNEU", desc: "Formular aus einer Grundform anlegen: Papier, Schriftfeld, Pfade", own: true, run: () => store.set({ dialog: "form-new" }) },
  { id: "tool.field", label: "Feld", cmd: "FELD", desc: "Datenfeld ins Formular setzen: Stelle klicken, Feld wählen" },
  { id: "form.paths", label: "Pfade", cmd: "FORMULARPFADE", desc: "Pfadeinteilung des Formulars: erster Pfad und Anzahl", own: true, run: () => store.set({ dialog: "form-paths" }) },
  { id: "form.frame", label: "Rahmen einlesen", cmd: "FORMULARRAHMEN", desc: "Rahmen und Schriftfeld aus DXF oder SVG ins Formular übernehmen", own: true, run: () => void importFrame() },
  { id: "form.areas", label: "Listenflächen", cmd: "FORMULARLISTEN", desc: "Flächen, in die Listenblätter auf diesem Formular schreiben", own: true, run: () => store.set({ dialog: "form-areas" }) },
  { id: "form.check", label: "Formular prüfen", cmd: "FORMULARPRUEFEN", desc: "Pflichtfelder des Schriftfelds nach ISO 7200", own: true, run: () => void checkForm() },
  { id: "sheet.renumber", label: "Verschieben", cmd: "BLATTVERSCHIEBEN", desc: "Blatt bekommt eine neue Nummer", own: true, run: () => store.set({ dialog: "page-move", dialogPage: store.get().page }) },
  { id: "sheet.remove", label: "Entfernen", cmd: "BLATTENTFERNEN", own: true, run: () => store.set({ dialog: "page-remove", dialogPage: store.get().page }) },
  { id: "sheet.next", label: "Nächstes Blatt", cmd: "BLATTWEITER", keys: "Bild ab", run: () => sheet()?.stepPage(1) },
  { id: "sheet.prev", label: "Vorheriges Blatt", cmd: "BLATTZURÜCK", keys: "Bild auf", run: () => sheet()?.stepPage(-1) },
  { id: "sheet.refresh", label: "Aktualisieren", cmd: "AKTUALISIEREN", desc: "Querverweise und Kontaktspiegel", stage: T4 },
  { id: "check.connections", label: "Verbindungen prüfen", cmd: "PRÜFEN", keys: "Strg+Umschalt+P", stage: T6 },
  // Project
  { id: "proj.create", label: "Projekt anlegen", cmd: "PROJEKTANLEGEN", desc: "Projektdatei (.kxp) für das offene Schema anlegen, aus seinen Projektdaten", own: true, run: () => void projectCreate() },
  { id: "proj.join", label: "Zu Projekt hinzufügen", cmd: "PROJEKTHINZU", desc: "Das offene Schema in ein bestehendes Projekt (.kxp) aufnehmen; es muss im Ordner des Projekts oder darunter liegen", own: true, run: () => void projectJoin() },
  { id: "proj.data", label: "Projektinformationen", cmd: "PROJEKTDATEN", desc: "Projektnummer, Kunde, Bearbeiter … und ihr Ziel im Schriftfeld", own: true, run: () => openPanel("proj.data") },
  { id: "proj.company", label: "Firmenprofil", cmd: "FIRMENPROFIL", desc: "Firmentexte, Logo und Standardformular im Firmenordner", own: true, run: () => openPanel("proj.company") },
  { id: "proj.buildings", label: "Gebäude und Anlagen", cmd: "GEBAEUDE", desc: "Areal, Gebäude, Geschosse, Räume und Zonen des Projekts, aus IFC eingelesen oder von Hand; Räume als Orte (++); Anlagen mit Gewerk, Stand und versorgten Räumen", own: true, run: () => openPanel("proj.buildings") },
  { id: "proj.engineering", label: "Anlagenmodell", cmd: "ANLAGENMODELL", desc: "Anlagen, Aggregate, Datenpunkte, Bussegmente, Busgeräte und Stationen als Tabellen: Zellen bearbeiten, viele Zeilen aus Excel einfügen, Anlage kopieren, nach Excel oder CSV und zurück", own: true, run: () => openPanel("proj.engineering") },
  { id: "proj.offers", label: "Offerten und Aufträge", cmd: "OFFERTEN", desc: "Offerten des Projekts: Mengen im Schema gezählt, Preise aus dem Artikelstamm, beim Versand festgehalten; zeigt, was sich seither im Schema geändert hat. Angenommene Offerten werden zu Aufträgen, Änderungen zu Nachträgen; Aufträge ans ERP", own: true, run: () => openPanel("proj.offers") },
  { id: "proj.documents", label: "Dokumente und Planversand", cmd: "DOKUMENTE", desc: "Ein Dokument je Blatt mit Nummer, Revision und Freigabe; Planversand an die Beteiligten: wer hat welche Revision von welchem Dokument, und wo ist sie überholt", own: true, run: () => openPanel("proj.documents") },
  { id: "proj.attributes", label: "Merkmale", cmd: "MERKMALE", desc: "Eigene Merkmale der Firma für Projekt, Anlagen, Räume und andere Objekte (z. B. Garantie bis); erscheinen in jedem Projekt, in Listen und bei den Objekten", own: true, run: () => openPanel("proj.attributes") },
  { id: "proj.addressbook", label: "Adressbuch", cmd: "ADRESSBUCH", desc: "Firmen und Personen für alle Projekte, Einlesen aus vCard, CSV und Excel", own: true, run: () => openPanel("proj.addressbook") },
  { id: "proj.number", label: "Nummerieren", cmd: "NUMMERIEREN", stage: T4 },
  { id: "proj.tagrule", label: "Nach Pfad", cmd: "KENNZEICHENPFAD", desc: "Kennzeichen aus Blatt, Kennbuchstabe und Pfad (Motor auf Blatt 101, Pfad 2: -101M2; mehrere im Pfad -101X2.1, .2), auch Klemmenleisten; folgt beim Verschieben und Löschen. Muster in den Projekt-Einstellungen. Von Hand gesetzte bleiben, „auto“ im Kennzeichen gibt sie zurück.", own: true, on: () => store.get().tagRule, run: () => void execKernel("proj.tagrule", store.get().tagRule ? "nummer" : "pfad") },
  { id: "proj.translate", label: "Übersetzen", cmd: "ÜBERSETZEN", desc: "Feste Texte mit einer Tabelle Texte_xx.txt ersetzen, zurückübersetzen, fehlende Wörter als CSV, PDF", own: true, run: () => openPanel("proj.translate") },
  { id: "proj.settings", label: "Einstellungen", cmd: "PROJEKTEINSTELLUNGEN", desc: "Norm, Kennzeichenformat, Blattzahl, Optionen und Kennzeichen-Buchstaben des Projekts", own: true, run: () => openPanel("proj.settings") },
  { id: "proj.versions", label: "Versionen", cmd: "VERSIONEN", desc: "Revisionsbaum wie bei Git: Stände festhalten, Vorschläge der KI, Zweige, zurückholen", own: true, run: () => void showTab("versionen") },
  { id: "ver.save", label: "Version festhalten", cmd: "FESTHALTEN", desc: "Den Stand als Version festhalten (speichert das Schema)" },
  { id: "proj.revisions", label: "Revisionen", cmd: "REVISIONEN", desc: "Änderungsstand: neue Revision, Änderungen erfassen, freigeben, Schriftfeld schreiben", own: true, run: () => openPanel("proj.revisions") },
  { id: "list.open", label: "Liste", cmd: "LISTE", desc: "Liste des aktuellen Listenblatts als Tabelle in einem eigenen Tab: sortieren, filtern, suchen, nach Excel kopieren; folgt dem Schema (Pfeil: alle Listen)", own: true, run: () => void openCurrentList() },
  ...LISTS.map((l) => ({ id: `list.open.${l.id}`, label: l.title, cmd: `LISTE${l.id.toUpperCase()}`, desc: `${l.title} als Tabelle in einem eigenen Tab`, own: true, run: () => openListSheetTab(l.id) })),
  { id: "lists.editor", label: "Listen-Editor", cmd: "LISTENEDITOR", desc: "Eigene Listen der Firma oder des Projekts: Spalten aus allen Feldern, berechnete Werte, Vorlagen nach IEC 62027 und ISO 16484-3, Vorschau am offenen Schema", own: true, run: () => {
    editorTarget.id = "";
    openPanel("lists.editor");
  } },
  { id: "lists.manage", label: "Listen", cmd: "LISTEN", desc: "Stückliste, Geräte, Klemmen, Kabel als Tabelle bearbeiten, Listenblätter anlegen und ergänzen, CSV und Excel", own: true, run: () => void showTab("listen") },
  { id: "proj.plant.new", label: "Neue Anlage", cmd: "ANLAGENEU", desc: "Die Blätter einer neuen Anlage (=H12) nach Gewerk anlegen, mit Ort und Bezeichnung", own: true, run: () => openPanel("proj.plant.new") },
  { id: "proj.aggregates.take", label: "Aggregate ins Projekt", cmd: "AGGREGATEÜBERNEHMEN", desc: "Die Aggregate dieses Schemas ins Projekt übernehmen: das Projekt kennt sie dann für alle Schemas", stage: T2 },
  { id: "proj.plant.change", label: "Anlage/Ort ändern", cmd: "ANLAGEÄNDERN", desc: "=Anlage und +Ort für mehrere Blätter ändern; die Kennzeichen der Geräte folgen", own: true, run: () => openPanel("proj.plant.change") },
  { id: "proj.levels", label: "Ebenen", cmd: "EBENEN", desc: "Übergeordnete Funktion (==) je Anlage und Ort (++) je Ort nach IEC 81346", own: true, run: () => openPanel("proj.levels") },
  { id: "sheet.props", label: "Blatt-Eigenschaften", cmd: "BLATTEIGENSCHAFTEN", alias: "BE", desc: "Titel, =Anlage, +Ort, Index und Blattart des Blatts", own: true, run: () => openCurrentPageProps() },
  { id: "sheet.kind", label: "Blattart", cmd: "BLATTART", desc: "Blattart wählen: Automatisch, Elektro oder Prinzip (im Fenster Blatt-Eigenschaften)", own: true, run: () => openCurrentPageProps() },
  { id: "sheet.template", label: "Als Blattvorlage sichern", cmd: "BLATTVORLAGE", desc: "Das Blatt als Dokument sichern, z. B. als Blattvorlage für neue Blätter", own: true, run: () => void savePageTemplate(store.get().page || store.get().pages[0]?.num || 0) },
  { id: "file.recent", label: "Zuletzt geöffnet", cmd: "ZULETZT", desc: "Die zuletzt geöffneten Schemas", own: true, run: () => openPanel("file.recent") },
  { id: "cab.view", label: "Schaltschrank", cmd: "SCHALTSCHRANK", desc: "Schaltschrank-Ansicht anlegen, Geräte auf den Hutschienen verschieben, aktualisieren", own: true, run: () => openPanel("cab.view") },
  { id: "cab.update", label: "Schaltschrank aktualisieren", cmd: "SCHRANKAKTUALISIEREN", desc: "Geräte des Schranks, die noch auf keiner Schiene stehen, auf die Schienen setzen", stage: T4 },
  { id: "eval.lists", label: "Auswertungen", cmd: "AUSWERTUNGEN", desc: "Reiter «Listen»: Geräte, Stückliste, Klemmen, Kabel, Adern, Verbindungen, Datenpunkte und Bauteilliste mit Preisen ansehen und als CSV oder Excel ausgeben", own: true, run: () => void showTab("listen") },
  { id: "art.list", label: "Artikel", cmd: "ARTIKEL", desc: "Artikelstamm der Firma als Tabelle: Preise, Lieferanten, Artikelnummern, ETIM; Preislisten (Excel, CSV, BMEcat) einlesen und ausgeben", own: true, run: () => void showTab("artikel") },
  { id: "dev.type", label: "Artikeltyp", cmd: "ARTIKELTYP", desc: "Artikeltyp des gewählten Geräts aus Artikeldaten und Artikelstamm wählen", own: true, run: () => openPanel("dev.type") },
  { id: "dev.article", label: "Artikel zuweisen", cmd: "ARTIKELZUWEISEN", desc: "Produkt des Katalogs dem gewählten Gerät zuweisen: Typ und Anschlussbezeichnungen", own: true, run: () => openPanel("dev.article") },
  { id: "dev.aux", label: "Hilfskontakt", cmd: "HILFSKONTAKT", desc: "Gewählten Hilfskontaktblock einem anderen Hauptgerät zuordnen", own: true, run: () => openPanel("dev.aux") },
  { id: "insert.macro.save", label: "Als Baustein speichern", cmd: "MAKROSPEICHERN", desc: "Auswahl mit Platzhaltern speichern oder Makros und Netze verwalten", own: true, run: () => openPanel("insert.macro.save") },
  { id: "tpl.convert", label: "Firmenordner umwandeln", cmd: "FIRMENORDNERUMWANDELN", desc: "Die Blattvorlagen des Firmenordners (alte .ewd-Seiten) ins KXS-Format umwandeln; die alten Dateien bleiben", own: true, run: () => void execKernel("tpl.convert") },
  { id: "tpl.export", label: "Blattvorlagen für MacSchema", cmd: "VORLAGENEXPORT", desc: "Die Blattvorlagen des Firmenordners als MacSchema-Seiten (.ewd) in einen Ordner schreiben; Tabellen, lose Gerätetexte und die Blattart gibt es dort nicht", own: true, run: () => void exportTemplates() },
  { id: "cat.edit", label: "Katalog pflegen", cmd: "KATALOGPFLEGE", desc: "Produkte anlegen, ändern, abkündigen; Produktliste (Excel, CSV) und Herstellerdaten (BMEcat) einlesen; Katalog als CSV ausgeben", own: true, run: () => openPanel("cat.edit") },
  { id: "sym.edit", label: "Symbol-Editor", cmd: "SYMBOLEDITOR", desc: "Auswahl als Symbol der Firmenbibliothek speichern, Name, Gruppe, Art und Anschlüsse ändern, Symbole löschen", own: true, run: () => openPanel("sym.edit") },
  { id: "sym.import", label: "Symbole einlesen", cmd: "SYMBOLEEINLESEN", desc: "Symbolpaket (.kloxysym), Bibliotheksordner (.ewl), Symbol (.ews) oder die Symbole des offenen Schemas in eine Firmenbibliothek übernehmen, mit Vorschau und Konflikten", own: true, run: () => openSymbolImport() },
  { id: "sym.import.project", label: "Symbole aus Schema", cmd: "SYMBOLEAUSPROJEKT", desc: "Die Symbole, die im offenen Schema stecken, als Bibliothek übernehmen (Kundenschema ohne Bibliothek)", own: true, run: () => openSymbolImport("projekt") },
  { id: "sym.convert", label: "Bibliothek umwandeln", cmd: "BIBLIOTHEKUMWANDELN", desc: "Die Symbole der Firmenbibliotheken zusätzlich als Definitionen in einem Ordner daneben (.kxl) ablegen; die Symboldateien (.ews) bleiben", stage: T4 },
  // View
  { id: "view.zoomin", label: "Vergrössern", cmd: "ZOOMPLUS", keys: "Strg++", run: () => sheet()?.zoomBy(1.25) },
  { id: "view.zoomout", label: "Verkleinern", cmd: "ZOOMMINUS", keys: "Strg+-", run: () => sheet()?.zoomBy(1 / 1.25) },
  { id: "tab.open", label: "Blatt in neuem Tab", cmd: "TABNEU", keys: "", desc: "Das aktuelle Blatt in einem eigenen Tab öffnen", own: true, run: () => openSheetTab(store.get().page) },
  { id: "tab.close", label: "Tab schliessen", cmd: "TABZU", keys: "Strg+W", own: true, run: () => closeSheetTab() },
  { id: "tab.next", label: "Nächster Tab", cmd: "TABWEITER", keys: "Strg+Tab", own: true, run: () => stepSheetTab(1) },
  { id: "tab.detach", label: "Tab lösen", cmd: "TABLÖSEN", keys: "", desc: "Den aktiven Blatt-Tab in einem eigenen Fenster zeigen (auch: Tab aus der Leiste ziehen)", own: true, run: () => void detachAtCursor() },
  { id: "tab.prev", label: "Vorheriger Tab", cmd: "TABZURÜCK", keys: "Strg+Umschalt+Tab", own: true, run: () => stepSheetTab(-1) },
  { id: "view.fit", label: "Blattbreite", cmd: "ZOOMBREITE", alias: "ZB", keys: "Strg+0", run: () => sheet()?.fitWidth(true) },
  { id: "dev.perf", label: "Leistungsanzeige", cmd: "LEISTUNG", keys: "Strg+Umschalt+F9", desc: "Entwickler-Anzeige unten links: Bildzeit, Zeiger bis Overlay, Aufträge an den Kern, Bilder im Zwischenspeicher", own: true, run: () => sheet()?.togglePerf() },
  { id: "view.paper", label: "Blatt weiss", cmd: "BLATTWEISS", desc: "Blatt weiss statt dunkel (Druck ist immer weiss)", run: () => togglePaper(), on: () => !effectiveTheme(getSheetPref(), store.get().paperDark).dark },
  { id: "view.scheme", label: "Farbschema", cmd: "FARBSCHEMA", desc: "Farbschema der Oberfläche wählen: Standard, Material Light, Feldbus, Dracula (der Knopf schaltet weiter, der Pfeil zeigt die Liste)", own: true, run: () => cycleScheme() },
  ...SCHEMES.map((s): Command => ({ id: `scheme.${s.id}`, label: s.name, cmd: `FARBSCHEMA${s.id.toUpperCase()}`, desc: s.note, own: true, run: () => void chooseScheme(s.id), on: () => currentScheme() === s.id })),
  { id: "view.theme", label: "Blatt-Design", cmd: "BLATTDESIGN", desc: "Aussehen des Blatts wählen: Leitwarte, Blaupause, Phosphor, Papier, Graphit, Feldbus, Dracula (der Knopf schaltet weiter, der Pfeil zeigt die Liste)", own: true, run: () => { cycleSheetTheme(); store.set({ message: `Blatt-Design: ${SHEET_THEMES.find((t) => t.id === currentSheetThemeId())?.name ?? ""}` }); } },
  ...SHEET_THEMES.map((t): Command => ({ id: `theme.${t.id}`, label: t.name, cmd: `BLATT${t.name.toUpperCase()}`, desc: t.note, own: true, run: () => { chooseSheetTheme(t.id); store.set({ message: `Blatt-Design: ${t.name}` }); }, on: () => currentSheetThemeId() === t.id })),
  { id: "view.theme.more", label: "Blatt-Designs mit Vorschau …", cmd: "BLATTVORLAGEN", desc: "Einstellungen öffnen: Designs mit Vorschau, Hauptraster und Schein", own: true, run: () => openSettings({ key: "extra.sheet_design" }) },
  { id: "view.ribbon", label: "Menüband ein/aus", cmd: "MENÜBAND", keys: "Strg+F1", run: () => store.set({ ribbonOpen: !store.get().ribbonOpen }) },
  { id: "view.left", label: "Linke Spalte ein/aus", cmd: "SPALTELINKS", keys: "Strg+B", desc: "Blätter, Geräte und Aggregate ein- oder ausblenden", own: true, run: () => setPanels({ leftOpen: !store.get().leftOpen }), on: () => store.get().leftOpen },
  { id: "view.right", label: "Rechte Spalte ein/aus", cmd: "SPALTERECHTS", keys: "Strg+Umschalt+B", desc: "Eigenschaften und KI ein- oder ausblenden", own: true, run: () => setPanels({ rightOpen: !store.get().rightOpen }), on: () => store.get().rightOpen },
  { id: "view.bottom", label: "Unteren Bereich ein/aus", cmd: "BEREICHUNTEN", keys: "Strg+Umschalt+J", desc: "Prüfen, E/A-Tabelle und Datenpunkte ein- oder ausblenden; die Befehlszeile bleibt", own: true, run: () => setPanels({ bottomOpen: !store.get().bottomOpen }), on: () => store.get().bottomOpen },
  { id: "view.layout.reset", label: "Layout zurücksetzen", cmd: "LAYOUTZURÜCK", desc: "Alle Reiter an ihren Platz im Grundlayout, gelöste Fenster andocken, Breiten wie am Anfang", own: true, run: () => resetLayout() },
  { id: "view.chat.float", label: "KI lösen", cmd: "KILÖSEN", desc: "Die KI als eigenes Fenster lösen (etwa auf einen zweiten Bildschirm) oder wieder andocken. Jeder Reiter lässt sich auch ziehen oder per Rechtsklick lösen.", own: true, run: () => toggleChatFloat(), on: () => isFloat(zoneOfTab(dock.get(), "chat") ?? "") },
  { id: "view.focus", label: "Nur Blatt", cmd: "NURBLATT", keys: "F12", desc: "Alle Spalten, den unteren Bereich und das Menüband ausblenden; nochmal zeigt alles wieder", own: true, run: () => focusSheetOnly() },
  { id: "view.paths", label: "Pfadeinteilung", cmd: "PFADE", desc: "Spalten des Formulars als gestrichelte senkrechte Hilfslinien im Blatt zeigen oder verbergen", own: true, run: () => togglePaths(), on: () => getSettings()?.sheet.show_paths ?? false },
  { id: "view.grid", label: "Raster", cmd: "RASTER", keys: "F7", stage: T2 },
  { id: "view.snap", label: "Fangen", cmd: "FANG", keys: "F9", stage: T2 },
  { id: "view.track", label: "Fang-Spur", cmd: "SPUR", keys: "F11" },
  // Keep the command IDs and shortcuts as direct routes to tools.
  { id: "ws.prinzip", label: "Anlage und Katalog", cmd: "PRINZIP", keys: "Strg+1", own: true, run: () => store.set({ ribbonTab: "anlage", ribbonOpen: true }) },
  { id: "ws.elektro", label: "Elektrobauteile", cmd: "ELEKTRO", keys: "Strg+2", own: true, run: () => store.set({ ribbonTab: "elektro", ribbonOpen: true }) },
  { id: "ws.sps", label: "SPS / E/A", cmd: "SPS", keys: "Strg+3", own: true, run: () => {
    store.set({ ribbonTab: "module", ribbonOpen: true });
    showTab("steuerung");
    showTab("sps-belegung");
  } },
  { id: "view.findings", label: "Befunde", cmd: "BEFUNDEANZEIGEN", own: true, run: () => void showTab("pruefen") },
  // AI
  { id: "ai.overview", label: "Übersicht", cmd: "KIÜBERSICHT", desc: "Agenten und Aufträge des aktuellen Schemas", own: true, run: () => { showTab("chat"); store.set({ aiList: true }); } },
  { id: "ai.session", label: "Chat", cmd: "KISITZUNG", keys: "Strg+I", desc: "Schema-Chat öffnen und Eingabe fokussieren (auch Strg+L)", own: true, run: () => focusChat() },
  { id: "ai.check", label: "Schema prüfen", cmd: "KIPRÜFEN", desc: "Der Prüfer prüft das ganze Schema", own: true, run: () => void checkProject() },
  { id: "ai.agents", label: "Agenten", cmd: "AGENTEN", desc: "Agenten anlegen, ändern, duplizieren, löschen und ordnen", own: true, run: () => openPanel("ai.agents") },
  { id: "ai.access", label: "KI-Zugang", cmd: "KIZUGANG", desc: "Anbieter und API-Schlüssel", own: true, run: () => store.set({ dialog: "access" }) },
];

// Commands only the core knows (status bar, keys)
COMMANDS.push(
  { id: "linemode.90", label: "Linienmodus 90°", cmd: "MODUS90", on: () => store.get().lineMode === "90" },
  { id: "linemode.auto", label: "Linienmodus Auto", cmd: "MODUSAUTO", on: () => store.get().lineMode === "auto" },
  { id: "linemode.45", label: "Linienmodus 45°", cmd: "MODUS45", on: () => store.get().lineMode === "45" },
  { id: "linemode.frei", label: "Linienmodus Frei", cmd: "MODUSFREI", on: () => store.get().lineMode === "frei" },
  { id: "edit.selectall", label: "Alles wählen", cmd: "ALLES", alias: "AL", keys: "Strg+A" },
  { id: "mod.rotate.left", label: "90° links drehen", cmd: "DREHENLINKS", desc: "Auswahl um 90° nach links drehen" },
  { id: "mod.rotate.180", label: "180° drehen", cmd: "DREHEN180" },
  { id: "mod.flip", label: "Senkrecht spiegeln", cmd: "SPIEGELNSENKRECHT" },
  { id: "mod.front", label: "Nach vorne", cmd: "NACHVORNE", desc: "Auswahl in der Zeichenreihenfolge nach vorne" },
  { id: "mod.back", label: "Nach hinten", cmd: "NACHHINTEN", desc: "Auswahl in der Zeichenreihenfolge nach hinten" },
);

// Editing and navigation: clipboard, search, references, history (core: clipboard, search, xlink)
COMMANDS.push(
  { id: "edit.copy", label: "In die Ablage kopieren", cmd: "ABLAGEKOPIE", keys: "Strg+C", desc: "Auswahl in die Zwischenablage (Geräte vollständig)" },
  { id: "edit.cut", label: "Ausschneiden", cmd: "AUSSCHNEIDEN", keys: "Strg+X", desc: "Auswahl in die Zwischenablage und vom Blatt nehmen" },
  { id: "edit.paste", label: "Einfügen", cmd: "EINFÜGEN", keys: "Strg+V", desc: "Zwischenablage an der Zeigerstelle einfügen; neue Geräte bekommen neue Kennzeichen", own: true, run: () => void pasteAtPointer(false) },
  { id: "edit.paste.orig", label: "An Originalposition einfügen", cmd: "EINFÜGENORIGINAL", keys: "Strg+Umschalt+V", desc: "Zwischenablage an denselben Koordinaten auf dem gezeigten Blatt einfügen", own: true, run: () => void pasteAtPointer(true) },
  { id: "edit.find", label: "Suchen", cmd: "SUCHEN", keys: "Strg+F", desc: "Texte auf allen Blättern suchen; Klick auf einen Treffer springt hin", own: true, run: () => openPanel("edit.find") },
  { id: "edit.replace", label: "Ersetzen", cmd: "ERSETZEN", desc: "Texte auf allen Blättern ersetzen (ein Treffer oder alle)", own: true, run: () => openPanel("edit.find") },
  { id: "edit.rename", label: "Text ändern", cmd: "TEXTÄNDERN", keys: "F2", desc: "Text oder Kennzeichen der Auswahl ändern", own: true, run: () => void renameSelection() },
  { id: "xlink.follow", label: "Verweis folgen", cmd: "VERWEIS", alias: "J", keys: "Strg+J", desc: "Zum Gegenstück des gewählten Kontakts, Verweises oder der Abbruchstelle springen (auch Doppelklick, Strg+Klick)" },
  { id: "nav.back", label: "Zurück im Verlauf", cmd: "VERLAUFZURÜCK", keys: "Alt+←", desc: "Zur vorherigen besuchten Stelle" },
  { id: "nav.forward", label: "Vor im Verlauf", cmd: "VERLAUFVOR", keys: "Alt+→", desc: "Zur nächsten besuchten Stelle" },
  { id: "sheet.first", label: "Erstes Blatt", cmd: "ERSTESBLATT", keys: "Pos1", run: () => firstLastPage(false) },
  { id: "sheet.last", label: "Letztes Blatt", cmd: "LETZTESBLATT", keys: "Ende", run: () => firstLastPage(true) },
);

// Checks and simulation (core: checks, standard, sim, revview; windows in check/CheckPanels.tsx)
COMMANDS.push(
  { id: "check.designations", label: "Kennbuchstaben", cmd: "KENNBUCHSTABEN", desc: "Kennzeichen prüfen, die vom Profil (DIN 40719, IEC 81346) abweichen, und umstellen", own: true, run: () => openPanel("check.designations") },
  { id: "proj.designations.apply", label: "Kennbuchstaben umstellen", cmd: "KENNBUCHSTABENUMSTELLEN", desc: "Alle Kennzeichen auf das gewählte Profil umstellen und neu nummerieren", own: true, run: () => openPanel("check.designations") },
  { id: "check.standard", label: "Standard prüfen", cmd: "STANDARDPRÜFEN", desc: "Schema gegen den Firmenstandard prüfen: Befunde je Blatt, einzeln oder alle korrigieren", own: true, run: () => void runStd() },
  { id: "check.standard.rules", label: "Firmenstandard", cmd: "FIRMENSTANDARD", desc: "Regeln des Firmenstandards ansehen und bearbeiten", own: true, run: () => openPanel("check.standard.rules") },
  { id: "check.texts", label: "Texte prüfen", cmd: "TEXTEPRÜFEN", desc: "Kanaltexte der E/A-Boxen gegen das angeschlossene Gerät prüfen und nachführen", own: true, run: () => void runTexts() },
  { id: "check.devices", label: "Geräte prüfen", cmd: "GERÄTEPRÜFEN", desc: "Anschlüsse, die an zwei Stellen gezeichnet sind, Teilsymbole ohne Gerät, und die Verdrahtung gegen den Gerätetyp: Spannung, L auf PE, Signal, Kontakte, Überlast", own: true, run: () => void runDevices() },
  { id: "check.pipes", label: "Rohrnetz prüfen", cmd: "ROHRNETZ", desc: "Rohre der Prinzipblätter prüfen: offene Anschlüsse, Medien, Abgleich mit dem Anlagenmodell", own: true, run: () => void runPipes() },
  { id: "check.pipeline", label: "Prüfablauf", cmd: "PRÜFABLAUF", desc: "Den Prüfablauf des Projekts oder der Firma ausführen und den Bericht beim Projekt behalten" },
  { id: "check.pipeline.edit", label: "Prüfablauf bearbeiten", cmd: "PRÜFABLAUFBEARBEITEN", desc: "Den Prüfablauf der Firma oder des Projekts aus Schritten zusammenstellen, Parameter einstellen und einen Probelauf machen", own: true, run: () => openPanel("check.pipeline.edit") },
  { id: "fix.renumber", label: "Kennzeichen neu nummerieren", cmd: "KENNZEICHENNEU", desc: "Geräte mit doppeltem Kennzeichen bekommen die nächste freie Nummer; ein Rückgängig-Schritt" },
  { id: "fix.colours", label: "Leiterfarben setzen", cmd: "LEITERFARBEN", desc: "Leiter, deren Farbe nicht zum Potential passt, bekommen die Farbe nach Norm; ein Rückgängig-Schritt" },
  { id: "fix.titleblock", label: "Schriftfeld füllen", cmd: "SCHRIFTFELDFÜLLEN", desc: "Leere Blatttitel bekommen den Namen der Dokumentart; ein Rückgängig-Schritt" },
  { id: "fix.references", label: "Querverweise ergänzen", cmd: "QUERVERWEISE", desc: "Querverweise und Kontaktspiegel zeigen, was das Register sagt; ein Rückgängig-Schritt" },
  { id: "check.attributes", label: "Attribute prüfen", cmd: "ATTRIBUTEPRÜFEN", desc: "Potentiale, Spannungen und Signale gegen die Attribute der Objekte prüfen (nur in KXS-Schemas)" },
  { id: "check.forms", label: "Schriftfelder prüfen", cmd: "SCHRIFTFELDPRÜFEN", desc: "Schriftfelder nach ISO 7200 prüfen: fehlende Pflichtfelder im Formular und leere Felder, die das Profil verlangt" },
  { id: "sim.toggle", label: "Schema einschalten", cmd: "EINSCHALTEN", alias: "E", desc: "Leitungen nach Spannung färben; Klick auf Taster, Schalter und Sicherungen schaltet; Klick auf eine Leitung zeigt ihr Potential über alle Blätter", own: true, run: () => void toggleSim(), on: () => checkUi.get().simOn },
  { id: "sim.area", label: "Bereich prüfen", cmd: "BEREICHPRÜFEN", alias: "B", desc: "Den markierten Bereich (z. B. eine Spulenschaltung) schalten: Geräte und Ablauf im Fenster", own: true, run: () => void areaCheck() },
  { id: "sim.reset", label: "Ausgangszustand", cmd: "AUSGANGSZUSTAND", desc: "Alle Taster los, Sicherungen ein, keine erzwungenen Kontakte", own: true, run: () => void simReset() },
  { id: "rev.view", label: "Revisionen im Blatt", cmd: "REVISIONENBLATT", desc: "Änderungen im Blatt markieren und mit einem früheren Index vergleichen", own: true, run: () => openPanel("rev.view") },
  { id: "rev.marks", label: "Änderungen markieren", cmd: "ÄNDERUNGENMARKIEREN", desc: "Änderungen der Revision als Farbmarken im Blatt zeigen oder verbergen", own: true, run: () => void toggleRevMarks(), on: () => checkUi.get().revMarksOn },
  { id: "rev.compare", label: "Revisionsvergleich", cmd: "REVISIONSVERGLEICH", desc: "Ein Blatt im früheren Stand und heute nebeneinander", own: true, run: () => openPanel("rev.view") },
  { id: "out.svg", label: "SVG", cmd: "SVG", desc: "Blatt als SVG", own: true, run: () => void exportSvg() },
  { id: "out.revpdf", label: "Revisions-PDF", cmd: "REVISIONSPDF", desc: "Änderungsliste und die geänderten Blätter mit Wolken als PDF", own: true, run: () => void exportRevPdf() },
);

// Settings, key overview, typical, rename aggregate, page folders (core: settings, plantcmd; windows in settings/SettingsPanels.tsx)
COMMANDS.push(
  { id: "app.settings", label: "Einstellungen", cmd: "EINSTELLUNGEN", keys: "Strg+,", desc: "Alle Einstellungen suchen und ändern, für Programm, Firmenstandard und Projekt", own: true, run: () => openSettings() },
  { id: "app.keys", label: "Tastenkürzel", cmd: "TASTEN", keys: "F1", desc: "Alle Tastenkürzel und Mausaktionen", own: true, run: () => openPanel("app.keys") },
  { id: "pr.typical", label: "Typical", cmd: "TYPICAL", desc: "Fertige Prinzipgruppe (Heizgruppe, Lüftung, Kessel mit Pufferspeicher) aufs Blatt setzen; die Aggregate entstehen im Anlagenmodell", own: true, run: () => openTypical() },
  { id: "pr.rename", label: "Aggregat umbenennen", cmd: "AGGREGATUMBENENNEN", desc: "Nummer und Bezeichnung eines Aggregats im Modell und in allen Spaltentiteln ändern", own: true, run: () => openPanel("pr.rename") },
  { id: "proj.folders", label: "Blattordner", cmd: "BLATTORDNER", desc: "Eigener Ordnerbaum über den Blättern, auch mit intelligenten Ordnern (Regel statt Blätter)", own: true, run: () => openPanel("proj.folders") },
);

const byId = new Map(COMMANDS.map((c) => [c.id, c]));

const listCommand = (l: ListKind): Command => ({ id: `list.open.${l.id}`, label: l.title, cmd: `LISTE${l.id.toUpperCase()}`, desc: `${l.title} als Tabelle in einem eigenen Tab`, own: true, run: () => openListSheetTab(l.id) });

/** The own lists of company and project in the menu «Liste» and the command line; the ones of the last project go. */
export function setOwnListCommands(own: ListKind[]) {
  const shipped = new Set(LISTS.map((l) => `list.open.${l.id}`));
  for (let i = COMMANDS.length - 1; i >= 0; i--) {
    const id = COMMANDS[i].id;
    if (id.startsWith("list.open.") && !shipped.has(id)) {
      COMMANDS.splice(i, 1);
      byId.delete(id);
    }
  }
  for (const l of own) {
    const c = listCommand(l);
    const have = byId.get(c.id);
    if (have) have.label = l.title;
    else {
      COMMANDS.push(c);
      byId.set(c.id, c);
    }
  }
  for (const l of LISTS) {
    const c = byId.get(`list.open.${l.id}`);
    if (c) c.label = own.find((o) => o.id === l.id)?.title ?? l.title;
  }
  const extra = own.filter((o) => !LISTS.some((l) => l.id === o.id)).map((o) => `list.open.${o.id}`);
  // the menu array is read when it opens: change it in place
  MENUS["list.open"].splice(0, MENUS["list.open"].length, "list.open", "-", ...LISTS.map((l) => `list.open.${l.id}`), ...(extra.length ? ["-", ...extra] : []), "-", "lists.editor");
}

/** The core reports which commands it runs: they lose the hint and go through `core.exec`. */
export function bindKernel(ids: string[]) {
  for (const id of ids) {
    const c = byId.get(id);
    if (!c) continue;
    c.stage = undefined;
    c.kernel = true;
    if (!c.own) c.run = () => void execKernel(id);
    if (id === "tool.select" || id === "tool.line" || id === "tool.point" || id === "tool.place" || id === "tool.text" || id === "tool.terminal" || id === "tool.multi")
      c.on = () => store.get().tool === id.slice(5);
    if (id === "mod.array") c.on = () => store.get().tool === "array";
    if (id === "mod.move") c.on = () => store.get().tool === "move";
    if (/^tool\.(shapes|rect|rrect|oval|arc|poly|curve|arrow)$/.test(id)) c.on = () => store.get().tool === "shape";
    if (id === "view.snap") c.on = () => store.get().gridSnap;
    if (id === "view.track") c.on = () => store.get().track;
    if (id === "view.grid") c.on = () => store.get().showGrid;
  }
}

/** Runs a command in the core and takes its result into the UI. */
const inflight = new Map<string, Promise<CommandOut>>();
let pendingLines = 0;

export function lineActivationPending() {
  return pendingLines > 0;
}

/**
 * Editing commands count every call: two quick undos, deletes, pastes, moves or page changes are two
 * steps and share no promise. Everything else (dialogs, files, selection, references) merges equal calls.
 */
const NO_COALESCE = /^(plc\.|edit\.|mod\.|nav\.|align\.|view\.|sheet\.(next|prev|first|last)$|tool\.(?!text\.commit$))/;

/** Same command with the same argument while it runs: the same result (double click, click plus Enter). */
export function execKernel(id: string, arg?: string): Promise<CommandOut> {
  // in a detached window the main window runs it: only there is the page view the result needs
  if (IS_PANEL) return remote ? remote.call<CommandOut>("exec", id, arg ?? null) : Promise.reject(new Error("Noch nicht mit dem Hauptfenster verbunden."));
  const page = store.get().page || store.get().pages[0]?.num || 0;
  const execute = () => drawingQueue.run(async () => {
    if (page) await core.setPage(page);
    // Start the save in order, then let the core write its snapshot in the background.
    const result = execKernelNow(id, arg);
    if (id !== "file.save" && id !== "file.saveas") await result;
    return { result };
  }).then(({ result }) => result);
  if (id === "tool.line") {
    pendingLines++;
    return execute().finally(() => { pendingLines--; });
  }
  if (NO_COALESCE.test(id)) return execute();
  const key = `${page}|${id}|${arg ?? ""}`;
  const running = inflight.get(key);
  if (running) return running;
  const p = execute().finally(() => inflight.delete(key));
  inflight.set(key, p);
  return p;
}

async function execKernelNow(id: string, arg?: string): Promise<CommandOut> {
  const r = arg === undefined ? await core.exec(id) : await core.execArg(id, arg);
  applyFlags(r.flags);
  // tool change from ribbon or command line: the page view clears ghost, trail and snap mark of the old
  // tool at once (else only at the next mouse move over the page)
  if (view.sheet && r.flags && view.sheet.tool !== r.flags.tool) view.sheet.onKernel("", r.flags);
  // file dialogs, locks and pulling proposals are not repeated with Enter or space
  // nor undo, redo, delete, cut and paste: an accidental Enter must not trigger them again
  const repeatable = !/^(plc\.|file\.|mod\.(un)?lock|mod\.protect|mod\.delete|auto\.accept|check\.|sheet\.refresh|proj\.number|edit\.(nudge|find|replace|undo|redo|cut|paste)|xlink\.|nav\.)/.test(id);
  store.set({ message: plainGate(r.message), ...(repeatable ? { lastCommand: id } : {}) });
  // saving held back the write-back into the EWF project at a red gate: ask for the reason and save again with it
  if (id === "file.save" && arg === undefined && r.message.includes(GATE_MARK)) askGate(r.message.slice(r.message.indexOf(GATE_MARK)), async (reason) => void (await execKernel("file.save", reason)));
  // open autoconnect proposals no longer hold after a command (the core drops them with every change)
  if (view.sheet && id !== "auto.accept") view.sheet.autoLinks = [];
  // show the command's new proposals at once (connect all)
  if (view.sheet && r.auto_links && r.auto_links[1].length) {
    view.sheet.autoPage = r.auto_links[0];
    view.sheet.autoLinks = r.auto_links[1];
    view.sheet.overDirty = true;
    view.sheet.kick();
  }
  if (r.changed.length) {
    refreshSheets(r.changed, r.gen);
    refreshProject();
  }
  if (id === "edit.undo" || id === "edit.redo" || /^(proj\.plant\.|sheet\.(props|kind)|twin\.)/.test(id)) void syncPages();
  if (r.ghost) void loadSymbol(r.ghost).then((d) => view.sheet?.setGhost(d?.items ?? null));
  for (const c of view.all) c.setSelection(r.selection, store.get().selectionPage);
  store.set(selectionPatch(r.selection, store.get().selectionPage));
  // paste, search, follow references: the core asks the view for a jump (page of the selection, scroll, choice)
  if (/^(edit\.(paste|find|replace)|xlink\.|nav\.)/.test(id)) await takeGoto();
  return r;
}

/** After undo/redo the page list may have changed (page new, removed, moved). */
export async function syncPages() {
  const w = await core.workspace();
  const have = store.get().pages;
  const same = w.pages.length === have.length && w.pages.every((p, i) => p.num === have[i].num && p.title === have[i].title);
  if (!same) applyPages(w, store.get().page);
}

export function command(id: string): Command {
  const c = byId.get(id);
  if (!c) throw new Error("Unbekannter Befehl: " + id);
  return c;
}

export function runCommand(id: string) {
  if (IS_PANEL) {
    void remote?.call("run", id).catch((e) => store.set({ message: String(e) }));
    return;
  }
  const c = command(id);
  if (c.stage || !c.run) {
    store.set({ message: `${c.label}: kommt mit ${c.stage ?? "einer späteren Etappe"}` });
    return;
  }
  c.run();
  // core commands report their result themselves; UI commands set the message here
  if (!c.kernel && !c.own) store.set({ lastCommand: id, message: c.on ? `${c.label}: ${c.on() ? "an" : "aus"}` : c.label });
}

/** Hits for the command line: short command first, then start of the command name, then part of the name. */
export function findCommands(query: string, max = 8): Command[] {
  const q = query.trim().toUpperCase();
  if (!q) return [];
  const score = (c: Command): number => {
    if (c.alias === q) return 0;
    if (c.cmd === q) return 1;
    if (c.cmd.startsWith(q)) return 2;
    if (c.label.toUpperCase().startsWith(q)) return 3;
    if (c.cmd.includes(q) || c.label.toUpperCase().includes(q)) return 4;
    return 99;
  };
  return COMMANDS.map((c) => [score(c), c] as const)
    .filter(([s]) => s < 99)
    .sort((a, b) => a[0] - b[0] || Number(!!a[1].stage) - Number(!!b[1].stage))
    .slice(0, max)
    .map(([, c]) => c);
}


/** The checker agent (runs without a model) checks the project; the column shows its result. */
async function checkProject() {
  const ai = store.get().ai;
  const agent = ai?.agents.find((a) => a.name === "Prüfer");
  if (!agent) return;
  store.set({ agent: agent.id, message: "Prüfer: Schema wird geprüft …" });
  const id = await core.aiSession(agent.id);
  await core.aiSend(id, "Prüfe das Schema", store.get().page);
  await syncAi();
}
