// Decisions of the device type tab in the symbol editor: connections, part symbols, which pin shows which connection.
// The check itself is in the core (`DeviceType::check_parts`).

import type { DevConn, DeviceType, PartSymbol, PinMap } from "./ipcDevType";

/** Every connection of the type, those of options with the option's label; a name only once. */
export function allConns(t: DeviceType): { name: string; option: string }[] {
  const out: { name: string; option: string }[] = [];
  const push = (c: DevConn, option: string) => {
    if (c.name.trim() && !out.some((x) => x.name === c.name)) out.push({ name: c.name, option });
  };
  t.connections.forEach((c) => push(c, ""));
  (t.options ?? []).forEach((o) => o.connections.forEach((c) => push(c, o.label)));
  return out;
}

/** Where a connection is shown: "part.pin" of each pin that shows it. */
export function shownAt(t: DeviceType, conn: string): [number, number][] {
  return (t.parts ?? []).flatMap((p, i) => p.pins.filter((m) => m.conn === conn).map((m) => [i, m.pin] as [number, number]));
}

/** The connection pin `pin` of part `part` shows, "" when none. */
export function connOfPin(t: DeviceType, part: number, pin: number): string {
  return t.parts?.[part]?.pins.find((m) => m.pin === pin)?.conn ?? "";
}

const withParts = (t: DeviceType, parts: PartSymbol[]): DeviceType => ({ ...t, parts });

/** Pin `pin` of part `part` shows `conn` (entered by hand); empty `conn` clears the pin. */
export function setPinConn(t: DeviceType, part: number, pin: number, conn: string): DeviceType {
  return withParts(
    t,
    (t.parts ?? []).map((p, i) => {
      if (i !== part) return p;
      const pins: PinMap[] = p.pins.filter((m) => m.pin !== pin);
      if (conn) pins.push({ pin, conn, origin: "stored" });
      return { ...p, pins: pins.sort((a, b) => a.pin - b.pin) };
    }),
  );
}

/** Part `part` becomes the main symbol of the set, the others part symbols. */
export function setMain(t: DeviceType, part: number): DeviceType {
  return withParts(t, (t.parts ?? []).map((p, i) => ({ ...p, main: i === part })));
}

export function addPart(t: DeviceType, p: PartSymbol): DeviceType {
  return withParts(t, [...(t.parts ?? []), p]);
}

/** Removes a part; when it was the main symbol, the first remaining one becomes it. */
export function removePart(t: DeviceType, part: number): DeviceType {
  const parts = (t.parts ?? []).filter((_, i) => i !== part);
  if (parts.length && !parts.some((p) => p.main)) parts[0] = { ...parts[0], main: true };
  return withParts(t, parts);
}

/** A new connection with the next free number. */
export function addConn(t: DeviceType): DeviceType {
  const names = new Set(allConns(t).map((c) => c.name));
  let n = t.connections.length + 1;
  while (names.has(String(n))) n++;
  return { ...t, connections: [...t.connections, { name: String(n), role: "other" }] };
}

/** Changes a connection of the type (a correction confirms it); a new name follows into the pins that showed the old one. */
export function patchConn(t: DeviceType, i: number, patch: Partial<DevConn>): DeviceType {
  const old = t.connections[i];
  if (!old) return t;
  const connections = t.connections.map((c, k) => (k === i ? { ...c, origin: "stored" as const, ...patch } : c));
  const renamed = patch.name !== undefined && patch.name !== old.name;
  const parts = renamed ? (t.parts ?? []).map((p) => ({ ...p, pins: p.pins.map((m) => (m.conn === old.name ? { ...m, conn: patch.name! } : m)) })) : t.parts;
  return { ...t, connections, parts };
}

/** Removes a connection of the type and the pins that showed it (unless an option brings the same name). */
export function removeConn(t: DeviceType, i: number): DeviceType {
  const old = t.connections[i];
  if (!old) return t;
  const connections = t.connections.filter((_, k) => k !== i);
  const still = (t.options ?? []).some((o) => o.connections.some((c) => c.name === old.name));
  const parts = still ? t.parts : (t.parts ?? []).map((p) => ({ ...p, pins: p.pins.filter((m) => m.conn !== old.name) }));
  return { ...t, connections, parts };
}

/** Name of a part for lists: the symbol's name, else its id; the main symbol marked. */
export function partLabel(p: PartSymbol, name: string): string {
  return `${name || p.symbol}${p.main ? " (Haupt)" : ""}`;
}

/**
 * The part being drawn after connections were assigned on the drawing surface (`assigned`, pins named after them):
 * each assigned connection maps to the pin of its name (entered by hand); other mappings stay unless their pin or
 * connection is taken by an assigned one or the pin no longer exists.
 */
export function partFromDrawing(part: PartSymbol, pinNames: string[], assigned: string[]): PartSymbol {
  const fresh: PinMap[] = [];
  for (const conn of assigned) {
    const pin = pinNames.findIndex((n) => n.trim() === conn);
    if (pin >= 0 && !fresh.some((m) => m.pin === pin)) fresh.push({ pin, conn, origin: "stored" });
  }
  const kept = part.pins.filter((m) => m.pin < pinNames.length && !assigned.includes(m.conn) && !fresh.some((f) => f.pin === m.pin));
  return { ...part, pins: [...kept, ...fresh].sort((a, b) => a.pin - b.pin) };
}

/** Connections of the type no pin of the set shows: what the drawing surface offers to draw next. */
export function unshown(t: DeviceType): string[] {
  return allConns(t)
    .map((c) => c.name)
    .filter((n) => shownAt(t, n).length === 0);
}

/** Text of the type in lists: maker, type and name. */
export function typeLabel(t: { maker: string; typ: string; name?: string }): string {
  return [t.maker, t.typ, t.name].filter((s) => !!s?.trim()).join(" ");
}

/** How many connections (with those of options) are still estimated. */
export function estimatedCount(t: DeviceType): number {
  return [...t.connections, ...(t.options ?? []).flatMap((o) => o.connections)].filter((c) => c.origin === "estimated").length;
}

/** Confirms estimated connections: connection `i` of the type, or with `i` undefined all, also those of options. */
export function confirmConns(t: DeviceType, i?: number): DeviceType {
  const ok = (c: DevConn, k: number) => (c.origin === "estimated" && (i === undefined || k === i) ? { ...c, origin: "stored" as const } : c);
  const options = i === undefined ? t.options?.map((o) => ({ ...o, connections: o.connections.map((c) => ok(c, -1)) })) : t.options;
  return { ...t, connections: t.connections.map(ok), options };
}
