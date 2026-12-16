// Persistent tool families. The sheet and selection never hide a family.

import { SHEET_THEMES } from "../sheet";
import { SCHEMES } from "../commands/scheme";
import { LISTS } from "../lists/listKinds";

export type RibbonItem =
  | { big: string; menu?: boolean }
  | { stack: string[] }
  /** small buttons without names, three rows, filled by column */
  | { grid: string[] }
  /** parts as circuit symbols (set from shell/parts.ts) */
  | { parts: string };

/** Modify on the start tab: icon grid (names on the modify tab and the selection context tab). */
const MODIFY_GRID: RibbonItem = { grid: ["mod.move", "mod.copy", "mod.rotate", "mod.mirror", "mod.array", "mod.swap", "mod.delete", "mod.lock", "mod.unlock"] };
const ALIGN_GRID: RibbonItem = { grid: ["align.left", "align.hcenter", "align.right", "align.top", "align.vcenter", "align.bottom", "align.hdist", "align.vdist"] };

/** Drop-down menus: command → variants (ids from the command register). The main part of the button runs the command itself. */
export const MENUS: Record<string, string[]> = {
  "tool.line": ["linemode.90", "linemode.auto", "linemode.45", "linemode.frei", "-", "tool.multi"],
  "tool.shapes": ["tool.rect", "tool.rrect", "tool.oval", "tool.arc", "tool.poly", "tool.curve", "tool.arrow"],
  "mod.rotate": ["mod.rotate", "mod.rotate.left", "mod.rotate.180", "-", "mod.mirror", "mod.flip", "-", "mod.front", "mod.back"],
  "file.pdf": ["file.pdf", "file.pdf1", "file.dxf", "out.svg", "out.revpdf", "-", "file.tokloxy"],
  "sim.toggle": ["sim.toggle", "sim.area", "sim.reset"],
  "check.connections": ["check.connections", "-", "check.texts", "check.pipes", "check.attributes", "check.forms", "check.devices", "check.standard.rules", "check.pipeline.edit"],
  "proj.revisions": ["proj.revisions", "-", "rev.marks", "rev.view", "rev.compare"],
  "view.theme": [...SHEET_THEMES.map((t) => `theme.${t.id}`), "-", "view.theme.more"],
  "view.scheme": SCHEMES.map((s) => `scheme.${s.id}`),
  "sym.edit": ["sym.edit", "-", "sym.import", "sym.import.project", "sym.convert"],
  "list.open": ["list.open", "-", ...LISTS.map((l) => `list.open.${l.id}`), "-", "lists.editor"],
};

export interface RibbonGroup {
  label: string;
  items: RibbonItem[];
}

export interface RibbonTab {
  id: string;
  label: string;
  groups: RibbonGroup[];
}

const datei: RibbonTab = {
  id: "datei",
  label: "Datei",
  groups: [
    { label: "Schema", items: [{ big: "file.open" }, { big: "file.save" }, { stack: ["file.new", "file.saveas", "file.recent"] }] },
    { label: "Ausgabe", items: [{ big: "file.pdf", menu: true }, { big: "file.print" }, { stack: ["file.pdf1", "file.dxf"] }] },
    { label: "Programm", items: [{ big: "app.settings" }, { big: "app.keys" }] },
  ],
};

const schema: RibbonTab = {
  id: "start",
  label: "Schema",
  groups: [
    { label: "KI", items: [{ big: "ai.session" }] },
    { label: "Entwurf", items: [{ big: "file.new" }, { stack: ["sheet.new", "sheet.props", "proj.data"] }] },
    { label: "Zeichnen", items: [{ big: "tool.select" }, { big: "tool.line", menu: true }, { big: "tool.symbol" }, { stack: ["tool.text", "tool.point", "tool.shapes"] }] },
    { label: "Ändern", items: [MODIFY_GRID] },
    { label: "Prüfen", items: [{ big: "view.findings" }, { stack: ["check.connections", "check.designations", "check.standard"] }] },
  ],
};

const elektro: RibbonTab = {
  id: "elektro",
  label: "Elektro",
  groups: [
    { label: "Zeichnen", items: [{ big: "tool.line", menu: true }, { stack: ["tool.select", "tool.multi", "insert.net"] }, { stack: ["tool.point", "tool.text", "tool.shapes"] }] },
    { label: "Bauteile", items: [{ parts: "elektro" }, { big: "tool.symbol" }] },
    { label: "Ändern", items: [MODIFY_GRID] },
    { label: "Ordnen", items: [{ big: "arr.connect" }, { big: "auto.page" }] },
  ],
};

const einfuegen: RibbonTab = {
  id: "einfuegen",
  label: "Einfügen",
  groups: [
    { label: "Symbole", items: [{ big: "tool.symbol" }, { big: "insert.kit" }, { stack: ["insert.macro", "insert.feeder"] }] },
    { label: "Netz", items: [{ big: "insert.net" }, { stack: ["tool.terminal", "tool.point"] }] },
    { label: "Beschriftung", items: [{ big: "tool.text" }, { stack: ["insert.date", "tool.shapes"] }] },
  ],
};

const aendern: RibbonTab = {
  id: "aendern",
  label: "Ändern",
  groups: [
    { label: "Ändern", items: [{ big: "mod.move" }, { big: "mod.copy" }, { stack: ["mod.rotate", "mod.mirror", "mod.array"] }, { big: "mod.delete" }] },
    { label: "Gerät", items: [{ big: "mod.swap" }] },
    { label: "Ordnen", items: [{ big: "arr.connect" }, { big: "auto.page" }, { stack: ["arr.wires", "arr.devices", "arr.grid"] }, { stack: ["mod.lock", "mod.unlock", "mod.unlock.page"] }] },
    { label: "Ausrichten", items: [ALIGN_GRID] },
  ],
};

const klemmenKabel: RibbonTab = {
  id: "klemmen",
  label: "Klemmen und Kabel",
  groups: [
    { label: "Klemmen", items: [{ big: "tool.terminal" }, { stack: ["term.number", "term.plan", "term.breaks"] }, { stack: ["term.standard"] }] },
    { label: "Kabel", items: [{ big: "cable.cable" }, { stack: ["cable.number", "cable.wirenums"] }] },
    { label: "Feldabgänge", items: [{ big: "insert.feeder" }, { stack: ["pr.reconcile"] }] },
    { label: "Auswertung", items: [{ big: "list.open", menu: true }, { big: "eval.lists" }, { big: "cab.view" }, { big: "art.list" }] },
  ],
};

const anlage: RibbonTab = {
  id: "anlage",
  label: "Anlage",
  groups: [
    { label: "Anlage", items: [{ big: "pr.aggregate" }, { big: "pr.datapoint" }, { stack: ["pr.typical", "pr.rename"] }] },
    { label: "Katalog", items: [{ big: "pr.catalog" }, { stack: ["pr.reconcile"] }] },
    { label: "Prinzip", items: [{ big: "pr.pipe" }, { parts: "prinzip" }, { big: "tool.symbol" }] },
  ],
};

export const sps: RibbonTab = {
  id: "module",
  label: "SPS",
  groups: [
    { label: "SPS", items: [{ big: "plc.cardsearch" }, { big: "plc.pick" }, { stack: ["plc.refresh"] }] },
    { label: "Bauteile", items: [{ parts: "sps" }, { big: "tool.symbol" }] },
  ],
};

const blatt: RibbonTab = {
  id: "blatt",
  label: "Blatt",
  groups: [
    { label: "Blätter", items: [{ big: "sheet.new" }, { stack: ["sheet.insert", "sheet.renumber", "sheet.remove"] }] },
    { label: "Wechseln", items: [{ stack: ["sheet.prev", "sheet.next"] }] },
    { label: "Blatt", items: [{ big: "sheet.refresh" }, { big: "check.connections", menu: true }, { big: "sheet.props" }] },
    { label: "Prüfen", items: [{ big: "sim.toggle", menu: true }, { stack: ["check.standard", "check.designations"] }] },
    { label: "Formular", items: [{ big: "sheet.form" }, { stack: ["form.open", "form.new", "form.check"] }, { big: "tool.field" }, { stack: ["form.paths", "form.frame", "form.areas"] }] },
  ],
};

const projekt: RibbonTab = {
  id: "projekt",
  label: "Projekt",
  groups: [
    { label: "Neu", items: [{ big: "file.new" }, { stack: ["proj.create", "proj.join"] }] },
    { label: "Projekt", items: [{ big: "proj.data" }, { big: "proj.company" }, { stack: ["proj.addressbook", "proj.buildings", "proj.engineering"] }, { stack: ["proj.offers", "proj.attributes", "proj.settings"] }, { stack: ["proj.translate"] }] },
    { label: "Kennzeichnung", items: [{ big: "proj.tagrule" }, { big: "proj.number" }] },
    { label: "Anlage", items: [{ big: "proj.plant.new" }, { big: "proj.levels" }, { big: "proj.folders" }] },
    { label: "Dokumentation", items: [{ big: "proj.versions" }, { big: "proj.revisions", menu: true }, { big: "proj.documents" }, { big: "list.open", menu: true }, { big: "lists.manage" }] },
    { label: "Firmenstandard", items: [{ big: "cat.edit" }, { big: "sym.edit", menu: true }, { big: "tpl.convert" }, { big: "tpl.export" }] },
  ],
};

const ausgabe: RibbonTab = {
  id: "ausgabe",
  label: "Ausgabe",
  groups: [{ label: "Ausgabe", items: [{ big: "file.pdf", menu: true }, { big: "file.print" }, { stack: ["file.pdf1", "file.dxf"] }] }],
};

const ansicht: RibbonTab = {
  id: "ansicht",
  label: "Ansicht",
  groups: [
    { label: "Zoom", items: [{ big: "view.fit" }, { stack: ["view.zoomin", "view.zoomout"] }] },
    { label: "Oberfläche", items: [{ big: "view.scheme", menu: true }] },
    { label: "Blatt", items: [{ big: "view.paper" }, { big: "view.theme", menu: true }, { stack: ["view.grid", "view.snap", "view.track"] }, { stack: ["view.paths"] }] },
    { label: "Fenster", items: [{ big: "view.ribbon" }, { stack: ["view.left", "view.right", "view.bottom"] }, { big: "view.focus" }, { stack: ["view.chat.float", "view.layout.reset"] }] },
  ],
};

const ki: RibbonTab = {
  id: "ki",
  label: "KI",
  groups: [
    { label: "Arbeitsbereich", items: [{ big: "ai.overview" }, { big: "ai.session" }, { big: "ai.check" }] },
    { label: "Verwalten", items: [{ big: "ai.agents" }, { big: "ai.access" }] },
  ],
};

export const tabs: RibbonTab[] = [datei, schema, einfuegen, aendern, elektro, klemmenKabel, anlage, blatt, projekt, ausgabe, ansicht, ki];
