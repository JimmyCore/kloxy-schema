// Bauteile im Menüband: ein Klick nimmt das Schaltzeichen an den Zeiger, der Pfeil wählt die Variante.
// Der Knopf merkt sich die zuletzt gewählte Variante (wie die geteilten Knöpfe in AutoCAD) und zeigt deren Bild.
// Vorne stehen die Symbole der Rollen des Firmenstandards (`roles`, gleiche Klemme wie Klemmen-Werkzeug und Feldabgang),
// dahinter Ids aus den Grundsymbolen; fehlt ein Symbol in der Bibliothek, meldet das Setzen den Fehler.

import { useSyncExternalStore } from "react";
import { core } from "../ipc";
import { execKernel } from "../commands/registry";
import { store, view } from "../state";
import { loadSymbol } from "./SymbolPicker";
import { symbolsIpc } from "../ipc_symbols";
import { onSymbolsChanged } from "./symbolCache";

export interface Part {
  id: string;
  label: string;
  /** Symbol-Ids nach den Rollen */
  variants: string[];
  /** Rollen des Firmenstandards (`msproject::roles`): ihre Symbole stehen vorne, das der ersten ist die Vorgabe */
  roles?: string[];
  /** Sonderfall Klemmen: Hauptklick setzt Klemmen auf Leitungen (Leiste wie zuletzt) */
  terminal?: boolean;
}

const ELEKTRO: Part[] = [
  { id: "sicherung", label: "Sicherung", roles: ["sicherung"], variants: ["ETF001", "ETF002", "ETF003", "ETF004"] },
  { id: "ls", label: "LS", roles: ["ls.1l", "ls.1ln", "ls.3l"], variants: ["ETF005", "ETF006", "ETF007", "ETF008", "ETF009"] },
  { id: "fi", label: "FI", variants: ["ETF012", "ETF013", "ETF010", "ETF011"] },
  { id: "motorschutz", label: "Motorschutz", roles: ["motorschutz", "trennschalter"], variants: ["ETQ007", "ETF033", "ETQ001", "ETQ002", "ETQ003"] },
  { id: "schuetz", label: "Schütz", roles: ["schuetz", "hilfsschuetz"], variants: ["ETK001", "ETK003", "ETK002", "ET1007"] },
  { id: "relais", label: "Relais", roles: ["relais"], variants: ["ETK004", "ETK005", "ETK006", "ETK009", "ETK012", "ETK010", "ETK011"] },
  { id: "motor", label: "Motor", roles: ["motor.3ph"], variants: ["ETM005", "ETM019", "ETM006", "ETM001", "ETM003", "ETM002"] },
  { id: "klemme", label: "Klemme", roles: ["klemme.erste", "klemme.folgende", "klemme.n", "klemme.pe", "klemme.trenn", "klemme.sicherung"], variants: ["ETX001", "ETX003", "ETX004", "ETX064", "ETX024"], terminal: true },
  { id: "kontakt", label: "Kontakt", roles: ["schliesser", "oeffner", "umschalter", "hauptkontakt", "hilfskontakt.ueberstrom"], variants: ["ET1001", "ET1002", "ET1003"] },
  { id: "schalter", label: "Schalter", roles: ["taster", "taster.oeffner"], variants: ["ETS001", "ETS003", "ETS005", "ETS007", "ETS009"] },
  { id: "lampe", label: "Lampe", roles: ["leuchte"], variants: ["ETH001", "ETH002", "ETH009", "ETH014"] },
  { id: "netzgeraet", label: "Netzgerät", roles: ["netzgeraet"], variants: ["ETT017", "ETT016", "ETT001", "ETT002"] },
];

const PRINZIP: Part[] = [
  { id: "ventilator", label: "Ventilator", roles: ["prinzip.ventilator"], variants: ["KTL001", "KTL002", "KTL003"] },
  { id: "pumpe", label: "Pumpe", roles: ["prinzip.pumpe"], variants: ["KTM003", "KTM001"] },
  { id: "klappe", label: "Klappe", roles: ["prinzip.luftklappe"], variants: ["KTZ001", "KTZ002", "KTZ003", "KTZ004"] },
  { id: "ventil", label: "Ventil", roles: ["prinzip.absperr", "prinzip.regelventil2", "prinzip.dreiweg", "prinzip.rueckschlag", "prinzip.strangregulier"], variants: ["KTY001", "KTY002", "KTY003", "KTY004", "KTY005", "KTY006", "KTY007"] },
  { id: "antrieb", label: "Antrieb", variants: ["KTX001", "KTX003", "KTX005", "KTX007", "KTX009"] },
  { id: "fuehler", label: "Fühler", roles: ["prinzip.temperatur", "prinzip.feuchte", "prinzip.druck"], variants: ["KTB002", "KTB001", "KTB004", "KTB003", "KTB006", "KTB007", "KTB008", "KTB009"] },
  { id: "erhitzer", label: "Erhitzer", roles: ["prinzip.lufterhitzer"], variants: ["KTE001", "KTE002"] },
  { id: "kuehler", label: "Kühler", roles: ["prinzip.luftkuehler"], variants: ["KTE003"] },
  { id: "filter", label: "Filter", roles: ["prinzip.luftfilter"], variants: ["KTE008", "KTE009", "KTE010"] },
  { id: "befeuchter", label: "Befeuchter", variants: ["KTE004", "KTE005", "KTE006", "KTE007"] },
  { id: "tauscher", label: "Tauscher", roles: ["prinzip.waermetauscher", "prinzip.wrg"], variants: ["KTD008", "KTD006", "KTD007"] },
  { id: "kessel", label: "Kessel", roles: ["prinzip.heizkessel", "prinzip.speicher", "prinzip.pufferspeicher"], variants: ["KTD003", "KTD004", "KTD005", "KTD001", "KTD002"] },
];

const SPS: Part[] = ELEKTRO.filter((p) => ["sicherung", "klemme", "relais", "kontakt", "lampe", "netzgeraet"].includes(p.id));

export const PART_SETS: Record<string, Part[]> = { elektro: ELEKTRO, prinzip: PRINZIP, sps: SPS };

// ------------------------------------------------------------------ zuletzt gewählte Variante, gesetztes Bauteil

// v2: gemerkt wird nur, was von der Vorgabe (Symbol der Rolle) abweicht; v1 hielt auch die alten Vorgaben fest
const KEY = "kloxy.parts.v2";
let last: Record<string, string> = read();
/** Bauteil, dessen Symbol gerade am Zeiger hängt (nur solange das Symbol-Werkzeug läuft) */
let armed = "";
const subs = new Set<() => void>();
let rev = 0;
const emit = () => {
  rev++;
  subs.forEach((f) => f());
};

function read(): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") ?? {};
  } catch {
    return {};
  }
}

/** Symbol je Rolle nach dem Firmenstandard (Schlüssel → Id), vom Kern geholt; leer bis zum Laden. */
let roleIds: Record<string, string> = {};

/** Die Varianten eines Bauteils: zuerst die Symbole seiner Rollen, dann die übrigen, ohne doppelte. */
export function variantsOf(p: Part): string[] {
  const out: string[] = [];
  for (const id of [...(p.roles ?? []).map((r) => roleIds[r]).filter(Boolean), ...p.variants]) {
    if (!out.some((o) => o.toUpperCase() === id.toUpperCase())) out.push(id);
  }
  return out;
}

export function currentVariant(p: Part): string {
  const v = last[p.id];
  const vs = variantsOf(p);
  return v && vs.includes(v) ? v : vs[0];
}

/** Neu zeichnen, wenn eine Variante gewählt oder ein Bauteil gesetzt wird. */
export function usePartsRev(): number {
  return useSyncExternalStore(
    (f) => {
      subs.add(f);
      return () => subs.delete(f);
    },
    () => rev,
  );
}

/** Ein anderes Symbol hängt jetzt am Zeiger (Symbol-Explorer, Wähler am Cursor): kein Bauteil-Knopf mehr gedrückt. */
export function disarmPart() {
  if (!armed) return;
  armed = "";
  emit();
}

export function isArmed(p: Part): boolean {
  return armed === p.id && store.get().tool === "place";
}

/** Symbol an den Zeiger (wie Klick im Symbol-Explorer). */
export async function placePart(p: Part, symId = currentVariant(p)) {
  const keep = symId === variantsOf(p)[0] ? undefined : symId;
  if (keep !== last[p.id]) {
    last = { ...last };
    if (keep) last[p.id] = keep;
    else delete last[p.id];
    try {
      localStorage.setItem(KEY, JSON.stringify(last));
    } catch {
      /* ohne Speicher gilt die Wahl bis zum Neustart */
    }
  }
  const r = await execKernel("tool.place", symId);
  armed = r.ok ? p.id : "";
  emit();
  if (r.ok) void loadSymbol(symId).then((d) => store.get().tool === "place" && view.sheet?.seedGhost(symId, d?.items ?? null));
}

/**
 * Klemmen auf Leitungen: gibt es eine zuletzt gewählte Leiste, geht es ohne Rückfrage weiter (ein Klick);
 * sonst fragt der Dialog nach der Leiste.
 */
export async function placeTerminals() {
  try {
    const c = await core.choices("termstrip", "");
    const first = c[0];
    if (first && first.hint.startsWith("zuletzt")) {
      const r = await execKernel("tool.terminal", first.arg);
      if (r.ok) {
        armed = "";
        emit();
        return;
      }
    }
  } catch {
    /* Dialog als Rückfall */
  }
  store.set({ dialog: "choose", choice: { title: "Klemmenleiste", cmd: "tool.terminal", kind: "termstrip", search: true } });
}

/** Name und Blattart eines Symbols (aus dem Baum der Bibliothek). Schlüssel in Grossschrift. */
const syms = new Map<string, { id: string; name: string; principle: boolean }>();
let namesLoad: Promise<void> | null = null;
export function symbolName(id: string): string {
  return syms.get(id.toUpperCase())?.name ?? id;
}
export function loadSymbolNames(): Promise<void> {
  if (!namesLoad) {
    const roles = symbolsIpc
      .roles()
      .then((rows) => {
        roleIds = Object.fromEntries(rows.filter((r) => r.current).map((r) => [r.key, r.current!.id]));
      })
      .catch(() => undefined);
    namesLoad = Promise.all([symbolsIpc.tree(), roles])
      .then(([t]) => {
        syms.clear();
        for (const l of t.libs)
          for (const s of l.sectors)
            for (const g of s.groups)
              for (const y of g.syms) {
                const k = y.id.toUpperCase();
                if (!syms.has(k)) syms.set(k, { id: y.id, name: y.name, principle: y.principle });
              }
        emit();
      })
      .catch(() => {
        namesLoad = null;
      });
  }
  return namesLoad;
}

// Bibliotheken oder Firmenstandard geändert: Namen und Rollen neu holen
onSymbolsChanged(() => {
  namesLoad = null;
  void loadSymbolNames();
});

// ------------------------------------------------------------------ Favoriten (im Kern gespeichert, wie im Symbol-Explorer)

let favs: string[] = [];
let favsLoaded = false;

/** Favoriten neu holen (beim Start und wenn das Fenster den Fokus bekommt: ein gelöster Explorer ändert sie im anderen Fenster). */
export function loadFavs(): Promise<void> {
  return symbolsIpc
    .lists()
    .then((l) => setFavs(l.favs))
    .catch(() => undefined);
}

/** Neue Favoritenliste übernehmen; meldet sie auch dem Symbol-Explorer im selben Fenster. */
export function setFavs(next: string[]) {
  favsLoaded = true;
  if (next.length === favs.length && next.every((f, i) => f === favs[i])) return;
  favs = next;
  emit();
}

export function isFav(id: string): boolean {
  return favs.some((f) => f.toUpperCase() === id.toUpperCase());
}

export async function setFav(id: string, on: boolean): Promise<void> {
  try {
    const l = await symbolsIpc.fav(id, on);
    setFavs(l.favs);
    window.dispatchEvent(new CustomEvent("kloxy:symlists", { detail: l }));
    store.set({ message: on ? `In der Leiste: ${symbolName(id)}` : `Aus der Leiste: ${symbolName(id)}` });
  } catch (e) {
    store.set({ message: String(e) });
  }
}

// ------------------------------------------------------------------ Aufbau der Leiste je Arbeitsbereich

/** Eintrag der Leiste: `p:<Bauteil>` (Standard) oder `f:<Symbol-Id>` (Favorit). */
export type BarKey = string;

interface BarPrefs {
  order: Record<string, BarKey[]>;
  hidden: Record<string, string[]>;
  /** Standard-Bauteile zeigen (Vorgabe: ja) */
  std: Record<string, boolean>;
}

const BAR_KEY = "kloxy.partbar.v1";
let bar: BarPrefs = readBar();

function readBar(): BarPrefs {
  try {
    const v = JSON.parse(localStorage.getItem(BAR_KEY) ?? "null");
    if (v && typeof v === "object") return { order: v.order ?? {}, hidden: v.hidden ?? {}, std: v.std ?? {} };
  } catch {
    /* Vorgabe */
  }
  return { order: {}, hidden: {}, std: {} };
}

function writeBar(next: BarPrefs) {
  bar = next;
  try {
    localStorage.setItem(BAR_KEY, JSON.stringify(next));
  } catch {
    /* gilt bis zum Neustart */
  }
  emit();
}

export function showsStd(ws: string): boolean {
  return bar.std[ws] !== false;
}

/** Favoriten der Blattart: Prinzip-Symbole im Prinzip, alle übrigen in Elektro und SPS. Erst nach dem Laden des Baums. */
function favsFor(ws: string): string[] {
  const out: string[] = [];
  for (const f of favs) {
    const s = syms.get(f.toUpperCase());
    if (!s) continue;
    if ((ws === "prinzip") === s.principle && !out.includes(s.id)) out.push(s.id);
  }
  return out;
}

/** Die Einträge der Leiste in ihrer Reihenfolge: gespeicherte Reihenfolge zuerst, Neues hinten (Standard vor Favoriten). */
export function barKeys(ws: string): BarKey[] {
  const hidden = new Set(bar.hidden[ws] ?? []);
  const std = showsStd(ws) ? (PART_SETS[ws] ?? []).filter((p) => !hidden.has(p.id)).map((p) => `p:${p.id}`) : [];
  const fav = favsFor(ws).map((id) => `f:${id}`);
  const all = new Set([...std, ...fav]);
  const ordered = (bar.order[ws] ?? []).filter((k) => all.has(k));
  const rest = [...std, ...fav].filter((k) => !ordered.includes(k));
  return [...ordered, ...rest];
}

export function partById(ws: string, id: string): Part | undefined {
  return (PART_SETS[ws] ?? []).find((p) => p.id === id);
}

/** Eintrag an eine neue Stelle (Index in der heutigen Reihenfolge, vor dem Verschieben gezählt). */
export function moveKey(ws: string, key: BarKey, to: number) {
  const keys = barKeys(ws);
  const from = keys.indexOf(key);
  if (from < 0) return;
  keys.splice(from, 1);
  keys.splice(Math.max(0, Math.min(keys.length, to > from ? to - 1 : to)), 0, key);
  writeBar({ ...bar, order: { ...bar.order, [ws]: keys } });
}

/** Aus der Leiste nehmen: Standard-Bauteil ausblenden, Favorit entfernen. */
export function removeKey(ws: string, key: BarKey) {
  if (key.startsWith("f:")) {
    void setFav(key.slice(2), false);
    return;
  }
  const id = key.slice(2);
  writeBar({ ...bar, hidden: { ...bar.hidden, [ws]: [...new Set([...(bar.hidden[ws] ?? []), id])] } });
}

export function toggleStd(ws: string) {
  writeBar({ ...bar, std: { ...bar.std, [ws]: !showsStd(ws) } });
}

/** Reihenfolge und ausgeblendete Standard-Bauteile zurück; Favoriten bleiben. */
export function resetBar(ws: string) {
  const drop = <T,>(r: Record<string, T>) => Object.fromEntries(Object.entries(r).filter(([k]) => k !== ws));
  writeBar({ order: drop(bar.order), hidden: drop(bar.hidden), std: drop(bar.std) });
}

/** Ein Symbol in die Leiste (als Favorit), auf Wunsch an eine bestimmte Stelle. */
export async function addToBar(ws: string, id: string, at?: number) {
  const s = syms.get(id.toUpperCase());
  const sid = s?.id ?? id;
  if (!isFav(sid)) await setFav(sid, true);
  if (s && (ws === "prinzip") !== s.principle) {
    store.set({ message: `${s.name} steht in der Leiste von ${s.principle ? "Prinzip" : "Elektro"}` });
    return;
  }
  if (at !== undefined) moveKey(ws, `f:${sid}`, at);
}

/** Favorit an den Zeiger. */
export async function placeFav(id: string) {
  const r = await execKernel("tool.place", id);
  armed = r.ok ? `f:${id}` : "";
  emit();
  if (r.ok) void loadSymbol(id).then((d) => store.get().tool === "place" && view.sheet?.seedGhost(id, d?.items ?? null));
}

export function isFavArmed(id: string): boolean {
  return armed === `f:${id}` && store.get().tool === "place";
}

export const favsReady = () => favsLoaded && syms.size > 0;

/** Einfügestelle in der Leiste unter der Zeigerposition (Mitte der Knöpfe als Grenze). */
export function dropIndexAt(x: number): number {
  const tiles = [...document.querySelectorAll<HTMLElement>("[data-partbar] [data-barkey]")];
  const i = tiles.findIndex((t) => {
    const r = t.getBoundingClientRect();
    return x < r.left + r.width / 2;
  });
  return i < 0 ? tiles.length : i;
}

/** Liegt die Zeigerposition über der Bauteil-Leiste? */
export function overBar(x: number, y: number): boolean {
  return !!document.elementFromPoint(x, y)?.closest("[data-partbar]");
}
