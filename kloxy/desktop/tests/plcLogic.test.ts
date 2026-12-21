// Logic of the PLC tabs (src/plc/plcLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  argVal,
  assignRows,
  assignedCount,
  autoArg,
  cardArg,
  cardHits,
  cardKey,
  cardOpen,
  cardStation,
  catalogFamily,
  catalogHits,
  channelRole,
  channelTitle,
  configArg,
  dropCommand,
  fieldArg,
  filterAssign,
  filterDemands,
  firstOfCards,
  hitBadge,
  insertArg,
  isSlotted,
  linkArg,
  moveHit,
  nextCell,
  openDemands,
  openForFinding,
  placeArg,
  portTerminals,
  settingArg,
  settingMissing,
  sourceLine,
  stationTag,
  usageTitle,
  usedChannels,
  visibleFindings,
} from "../src/plc/plcLogic.ts";
import type { ChannelView, DemandView, Finding, ModuleSummary, ModuleView, PlcSelection, StationView } from "../src/plc/ipc.ts";

const ch = (name: string, o: Partial<ChannelView> = {}): ChannelView => ({
  name,
  kind: "DI",
  address: null,
  terminals: [{ id: "X1.1", label: "I0", role: "" }, { id: "X1.2", label: "I0-", role: "" }],
  reference: [],
  signals: [],
  config: "fest",
  options: [],
  setting: null,
  manual: false,
  uses: [],
  state: null,
  drawn: "",
  ...o,
});

const info = (typ: string, kind: ModuleSummary["kind"] = "ea"): ModuleSummary => ({ typ, title: typ, family: "PCD", kind, summary: "", lifecycle: "aktiv", checked: true, incomplete: "", source: "", url: "", slots: 0 });

const card = (tag: string, channels: ChannelView[], typ = "PCD2.E110"): ModuleView => ({ info: info(typ), tag, channels, bus_5v: null, bus_vplus: null, notes: [], connector: "", settings: [], ports: [], drawn: "" });

const station = (id: number, cards: ModuleView[], o: Partial<StationView> = {}): StationView => ({
  id,
  tag: `-A${id}`,
  name: "",
  family: "PCD",
  family_name: "",
  head: info("PCD1.M2220", "cpu"),
  holders: [],
  bus_addr: null,
  rio: false,
  provisional: false,
  slots: cards.map((m, i) => ({ slot: i, base: null, unit: "", module: m, state: null })),
  usage: [["DI", 2, 8], ["DO", 0, 4]],
  state: null,
  drawn: "",
  ...o,
});

test("argVal replaces list separators and line breaks", () => {
  assert.equal(argVal("  a;b\nc\r\nd "), "a b c  d");
  assert.equal(argVal("plain"), "plain");
  assert.equal(argVal(";"), "");
});

test("dropping a module builds the plug command, with the slot when dropped on one", () => {
  assert.deepEqual(dropCommand({ kind: "module", typ: "PCD2.E110", label: "" }, { drop: "slot", station: "3", slot: "2" }), { cmd: "plc.module", arg: "aktion=stecken;station=3;steckplatz=2;typ=PCD2.E110" });
  assert.deepEqual(dropCommand({ kind: "module", typ: "A;B", label: "" }, { drop: "station", station: "3", slot: "2" }), { cmd: "plc.module", arg: "aktion=stecken;station=3;typ=A B" }, "a station takes the first free slot");
  assert.deepEqual(dropCommand({ kind: "module", typ: "X", label: "" }, {}), { cmd: "plc.module", arg: "aktion=stecken;station=;typ=X" });
});

test("dropping a data point builds the assign command", () => {
  assert.deepEqual(dropCommand({ kind: "dp", dp: "AHU.T1", cls: "AI", label: "" }, { drop: "channel", station: "1", slot: "0", channel: "AI2" }), { cmd: "plc.assign", arg: "station=1;steckplatz=0;kanal=AI2;dp=AHU.T1" });
  assert.deepEqual(dropCommand({ kind: "dp", dp: "x", cls: "DI", label: "" }, { station: "1", slot: "0" }), { cmd: "plc.assign", arg: "station=1;steckplatz=0;kanal=;dp=x" });
});

test("the argument builders", () => {
  assert.equal(placeArg(2), "station=2");
  assert.equal(placeArg(2, 0), "station=2;steckplatz=0", "slot 0 counts");
  assert.equal(placeArg(2, 1, "DI3"), "station=2;steckplatz=1;kanal=DI3");
  assert.equal(placeArg(2, undefined, "DI3"), "station=2;kanal=DI3");
  assert.equal(configArg(1, 2, "AI1", "PT1000"), "station=1;steckplatz=2;kanal=AI1;stellung=PT1000");
  assert.equal(settingArg(1, 2, "mode;x", "a\nb"), "station=1;steckplatz=2;name=mode x;wert=a b");
  assert.equal(fieldArg(1, 2, "DI1", "dp", "AHU.T1"), "aktion=aendern;station=1;steckplatz=2;kanal=DI1;feld=dp;wert=AHU.T1");
  assert.equal(insertArg(4, "PCD2.A400"), "aktion=stecken;station=4;typ=PCD2.A400");
  assert.equal(linkArg(1, 2, "DO1", "25/7"), "station=1;steckplatz=2;kanal=DO1;ziel=25/7");
  assert.equal(autoArg(3, " 2; "), "station=3;frei=2");
  assert.equal(autoArg(3, ""), "station=3", "empty: the setting applies");
});

test("card search offers placeable modules only, at most twelve", () => {
  const hits = [info("A", "cpu"), info("B", "traeger"), info("C", "ea"), info("D", "rio"), info("E", "komm"), info("F", "speicher")];
  assert.deepEqual(cardHits(hits).map((m) => m.typ), ["A", "C", "D", "E", "F"], "carriers are no cards");
  const many = Array.from({ length: 20 }, (_, i) => info(`M${i}`));
  assert.equal(cardHits(many).length, 12);
});

test("a card goes into the selected PLC, else the first one; remote I/O never takes cards", () => {
  const stations = [station(1, [], { rio: true }), station(2, []), station(3, [])];
  assert.equal(cardStation(stations, 3)?.id, 3);
  assert.equal(cardStation(stations, 1)?.id, 2, "a selected remote I/O is skipped");
  assert.equal(cardStation(stations, null)?.id, 2);
  assert.equal(cardStation([station(1, [], { rio: true })], null), undefined);
  assert.equal(cardArg(info("PCD2.E110", "ea"), { id: 3 }), "typ=PCD2.E110;station=3");
  assert.equal(cardArg(info("PCD1.M2220", "cpu"), { id: 3 }), "typ=PCD1.M2220", "a CPU is a new PLC");
  assert.equal(cardArg(info("RIO", "rio"), { id: 3 }), "typ=RIO");
  assert.equal(cardArg(info("PCD2.E110", "ea"), undefined), "typ=PCD2.E110", "no station to go into");
});

test("the highlighted hit stays in the list", () => {
  assert.equal(moveHit(0, "ArrowDown", 3), 1);
  assert.equal(moveHit(2, "ArrowDown", 3), 2);
  assert.equal(moveHit(1, "ArrowUp", 3), 0);
  assert.equal(moveHit(0, "ArrowUp", 3), 0);
  assert.equal(moveHit(1, "Enter", 3), 1);
  assert.equal(moveHit(0, "ArrowDown", 0), -1, "an empty list has no hit; the caller resets on new hits");
  assert.deepEqual((["rio", "cpu", "ea"] as const).map(hitBadge), ["E-Line", "SPS", ""]);
});

test("cards: used channels and open state", () => {
  const m = card("-A1.1", [ch("DI1", { uses: [{ dp: "x", device: "", class: "DI", signal: null, text: "" }] }), ch("DI2", { drawn: "12.3" }), ch("DI3")]);
  assert.equal(usedChannels(m), 2, "assigned or drawn");
  assert.equal(usedChannels(card("t", [])), 0);
  assert.equal(cardOpen(false, false), false);
  assert.equal(cardOpen(false, true), true);
  assert.equal(cardOpen(true, false), true, "a selected channel box opens all cards");
  assert.equal(cardOpen(true, true), false, "and a toggle closes one");
  assert.equal(usageTitle(station(1, [])), "DI 2/8, DO 0/4");
});

test("channel title lists kind, terminals, address and use text", () => {
  assert.equal(channelTitle(ch("DI1")), "DI, Klemme X1.1, X1.2");
  assert.equal(channelTitle(ch("DI1", { address: 16, uses: [{ dp: "x", device: "", class: "DI", signal: null, text: "Pumpe Stoerung" }] })), "DI, Klemme X1.1, X1.2, Adresse 16\nPumpe Stoerung");
  assert.equal(channelTitle(ch("DI1", { terminals: [], address: 0 })), "DI, Klemme ?, Adresse 0", "address 0 is an address");
});

test("channel role while a channel box is selected", () => {
  const box = (o: Partial<PlcSelection> = {}): PlcSelection => ({ role: "kanal", target: "1/2", page: 1, tag: "-A1.1", channel: "DI1", station: 1, slot: 0, linked: false, shape: "", choices: [{ station: 1, slot: 0, card: "-A1.1", typ: "", channel: "DI2", kind: "DI", terminals: "", address: null, dp: "", drawn: "", fits: true, current: false }], ...o });
  assert.deepEqual(channelRole(ch("DI2"), 1, 0, box()), { current: false, fits: true, take: true });
  assert.deepEqual(channelRole(ch("DI1"), 1, 0, box()), { current: true, fits: false, take: false }, "the box's own channel");
  assert.equal(channelRole(ch("DI2", { drawn: "5.1" }), 1, 0, box()).take, false, "already drawn");
  assert.equal(channelRole(ch("DI2"), 2, 0, box()).fits, false, "another card");
  assert.deepEqual(channelRole(ch("DI2"), 1, 0, null), { current: false, fits: false, take: false });
});

test("module extras", () => {
  assert.equal(settingMissing({ required: true, value: null, default: null }), true);
  assert.equal(settingMissing({ required: true, value: null, default: "0" }), false);
  assert.equal(settingMissing({ required: true, value: "1", default: null }), false);
  assert.equal(settingMissing({ required: false, value: null, default: null }), false);
  assert.equal(portTerminals({ terminals: [{ id: "X2.1", label: "A" }, { id: "X2.2", label: "nc" }, { id: "X10.3", label: "B" }, { id: "T4", label: "GND" }] }), "1 A, X10.3 B, T4 GND", "only a single digit connector prefix is cut");
  assert.equal(portTerminals({ terminals: [] }), "");
});

test("catalog: narrowing to the station's family", () => {
  assert.equal(catalogFamily(true, { rio: false, family: "PCD" }), "PCD");
  assert.equal(catalogFamily(false, { rio: false, family: "PCD" }), undefined);
  assert.equal(catalogFamily(true, { rio: true, family: "PCD" }), undefined, "remote I/O has no family of cards");
  assert.equal(catalogFamily(true, null), undefined);
  const hits = [info("A", "cpu"), info("B", "ea"), info("C", "komm"), info("D", "speicher"), info("E", "rio")];
  assert.deepEqual(catalogHits(hits, "PCD").map((m) => m.typ), ["B", "C", "D"]);
  assert.equal(catalogHits(hits, undefined).length, 5);
  assert.equal(isSlotted("ea"), true);
  assert.equal(isSlotted("cpu"), false);
});

test("source line joins what is known", () => {
  const m = (src: Partial<{ doc: string; rev: string; date: string; page: string; title: string }>) => ({ maker: "Saia", source: { doc: "26-123", rev: "E1", date: "", page: "", title: "", url: "", ...src } }) as Parameters<typeof sourceLine>[0];
  assert.equal(sourceLine(m({})), "Saia. Quelle: 26-123 E1 ");
  assert.equal(sourceLine(m({ date: "2024-05", page: "12", title: "Handbuch" })), "Saia. Quelle: 26-123 E1 (2024-05), S. 12, Handbuch");
});

const dem = (dp: string, o: Partial<DemandView> = {}): DemandView => ({ dp, device: "-B1", class: "AI", signal: null, text: "Vorlauf", placed: null, ...o });

test("data points: filter text and open ones", () => {
  const list = [dem("AHU.T1"), dem("AHU.P1", { placed: "-A1.1 AI2", text: "Druck", device: "-B2" }), dem("PUMP.M1", { class: "DO", text: "Pumpe" })];
  assert.deepEqual(filterDemands(list, "", false).map((d) => d.dp), ["AHU.T1", "AHU.P1", "PUMP.M1"]);
  assert.deepEqual(filterDemands(list, "", true).map((d) => d.dp), ["AHU.T1", "PUMP.M1"]);
  assert.deepEqual(filterDemands(list, " DRUCK ", false).map((d) => d.dp), ["AHU.P1"], "text, case-insensitive");
  assert.deepEqual(filterDemands(list, "do", false).map((d) => d.dp), ["PUMP.M1"], "the class counts");
  assert.deepEqual(filterDemands(list, "-b2", true), [], "open only and a placed match");
  assert.equal(openDemands(list), 2);
});

test("assignment table: rows, filters, cards", () => {
  const a = card("-A1.1", [ch("DI1", { uses: [{ dp: "AHU.T1", device: "-B1", class: "DI", signal: null, text: "Frost" }] }), ch("DI2")]);
  const b = card("-A1.2", [ch("DO1", { kind: "DO" })], "PCD2.A400");
  const stations = [station(1, [a, b]), station(2, [card("-A2.1", [ch("DI1")])])];
  const all = assignRows(stations);
  assert.deepEqual(all.map((r) => `${r.m.tag} ${r.c.name}`), ["-A1.1 DI1", "-A1.1 DI2", "-A1.2 DO1", "-A2.1 DI1"]);
  assert.deepEqual(all.map(cardKey), ["1:0", "1:0", "1:1", "2:0"]);
  assert.deepEqual(firstOfCards(all).map((r) => r.m.tag), ["-A1.1", "-A1.2", "-A2.1"]);
  assert.equal(assignedCount(all), 1);
  assert.equal(filterAssign(all, "", "", false).length, 4);
  assert.deepEqual(filterAssign(all, "", "1:1", false).map((r) => r.c.name), ["DO1"]);
  assert.deepEqual(filterAssign(all, "", "", true).map((r) => r.c.name), ["DI1"], "only assigned");
  assert.deepEqual(filterAssign(all, "frost", "", false).map((r) => r.c.name), ["DI1"], "the use text is searched");
  assert.deepEqual(filterAssign(all, "a400", "", false).map((r) => r.c.name), ["DO1"], "so is the module type");
  assert.deepEqual(filterAssign(all, "ahu.t1", "2:0", false), [], "card and text both apply");
  assert.deepEqual(assignRows([station(1, [])]), []);
});

test("editable cell moves one row", () => {
  assert.equal(nextCell(3, "Enter", false), 4);
  assert.equal(nextCell(3, "Enter", true), 2);
  assert.equal(nextCell(3, "ArrowDown", false), 4);
  assert.equal(nextCell(3, "ArrowUp", false), 2);
  assert.equal(nextCell(-1, "Enter", false), 0, "a cell not in the column starts at the top");
});

test("findings: hints on request, station tag, opening the finding's card", () => {
  const f = (severity: Finding["severity"], station: number | null, slot: number | null): Finding => ({ code: "C", severity, message: "", station, slot, channel: null, dp: null, source: "", fix: null });
  const list = [f("fehler", 1, 0), f("hinweis", null, null), f("warnung", 2, null)];
  assert.deepEqual(visibleFindings(list, false).map((x) => x.severity), ["fehler", "warnung"]);
  assert.equal(visibleFindings(list, true).length, 3);
  assert.equal(stationTag([{ id: 1, tag: "-A1" }], 1), "-A1");
  assert.equal(stationTag([{ id: 1, tag: "-A1" }], 9), "");
  assert.equal(stationTag([{ id: 1, tag: "-A1" }], null), "");
  const open = new Set(["1:1"]);
  assert.deepEqual([...openForFinding(open, { station: 1, slot: 0 })], ["1:1", "1:0"]);
  assert.deepEqual([...openForFinding(open, { station: 2, slot: null })], ["1:1"], "a finding of a station alone opens nothing");
  assert.deepEqual([...open], ["1:1"], "the input stays untouched");
});
