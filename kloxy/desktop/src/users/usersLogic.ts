// Pure logic of the users: role names, initials, editing the table of users and what keeps it from being saved. The core
// checks again when it saves (`kxcore::users::check`).

import type { Role, SignedIn, User } from "./ipc";

/** The roles a person can be given, in the order of the table; everyone draws. */
export const ROLES: { role: Role; label: string; short: string }[] = [
  { role: "standard", label: "Firmenstandard", short: "Standard" },
  { role: "catalog", label: "Katalog", short: "Katalog" },
  { role: "admin", label: "Benutzer verwalten", short: "Benutzer" },
];

export const has = (u: Pick<User, "roles"> | null | undefined, role: Role): boolean => role === "draw" || !!u?.roles.includes(role);

/** The roles as one line: "Zeichnen, Firmenstandard". */
export function rolesLine(u: Pick<User, "roles">): string {
  return ["Zeichnen", ...ROLES.filter((r) => has(u, r.role)).map((r) => r.label)].join(", ");
}

/** Initials of a name or an account: the first letter of each of up to three words (`andrin.witschi` gives `AW`). */
export function initials(name: string): string {
  const words = name.split(/[\s._-]+/).filter(Boolean);
  if (!words.length) return "";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return words
    .slice(0, 3)
    .map((w) => w[0])
    .join("")
    .toUpperCase();
}

/** How the person is shown in the title bar: initials, else the start of the account. */
export const badgeText = (who: Pick<SignedIn, "short" | "name" | "account"> | null): string => (who ? who.short || initials(who.name || who.account) || "?" : "");

/** The role switched on or off for the person in row `i`. */
export function setRole(users: readonly User[], i: number, role: Role, on: boolean): User[] {
  return users.map((u, k) => (k !== i ? u : { ...u, roles: on ? [...new Set([...u.roles, role])] : u.roles.filter((r) => r !== role) }));
}

/** One field of row `i` changed; the initials follow the name while nobody typed own ones. */
export function setField(users: readonly User[], i: number, field: "account" | "name" | "short", value: string): User[] {
  return users.map((u, k) => {
    if (k !== i) return u;
    const next = { ...u, [field]: value };
    if (field === "name" && (u.short === "" || u.short === initials(u.name))) next.short = initials(value);
    return next;
  });
}

export const addUser = (users: readonly User[]): User[] => [...users, { account: "", name: "", short: "", roles: ["draw"] }];

export const removeUser = (users: readonly User[], i: number): User[] => users.filter((_, k) => k !== i);

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

/** Why the list cannot be saved; empty when it can. */
export function usersProblem(users: readonly User[]): string {
  for (let i = 0; i < users.length; i++) {
    const u = users[i];
    if (!u.account.trim()) return `Zeile ${i + 1}: das Windows-Konto fehlt`;
    if (!u.name.trim()) return `${u.account}: der Name fehlt`;
    if (!u.short.trim()) return `${u.name}: das Kürzel fehlt`;
    if (u.short.trim().length > 4) return `${u.name}: das Kürzel hat höchstens 4 Zeichen`;
    if (users.slice(0, i).some((o) => same(o.account, u.account))) return `Das Konto ${u.account} steht zweimal in der Liste`;
  }
  if (users.length && !users.some((u) => has(u, "admin"))) return "Mindestens eine Person muss die Benutzer verwalten";
  return "";
}

/** Whether two lists say the same (order of the roles does not count). */
export function sameUsers(a: readonly User[], b: readonly User[]): boolean {
  const key = (l: readonly User[]) => JSON.stringify(l.map((u) => [u.account.trim(), u.name.trim(), u.short.trim(), ROLES.filter((r) => has(u, r.role)).map((r) => r.role)]));
  return key(a) === key(b);
}
