// The two pages of the settings window about people: "Konto" (who is signed in, read only, switch) under Programm, and
// "Benutzer" (the table of the company's users, staged like the other settings) under Firmenstandard.

import { Plus, Trash } from "@phosphor-icons/react";
import type { SignedIn, User } from "./ipc";
import { switchUser } from "./session";
import { addUser, badgeText, has, removeUser, ROLES, rolesLine, setField, setRole } from "./usersLogic";

/** The users as the window stages them: what is saved, what is edited, and whether this person may edit. */
export interface UsersStage {
  saved: User[] | null;
  draft: User[] | null;
  may: boolean;
  set: (list: User[]) => void;
}

export function AccountBlock({ who }: { who: SignedIn | null }) {
  if (!who) return <div className="st-empty">Niemand angemeldet</div>;
  const kind = who.alone ? "Ohne Firmenordner: alle Rechte" : who.guest ? "Gast: zeichnen" : rolesLine(who);
  return (
    <div className="us-account">
      <span className="us-badge is-big">{badgeText(who)}</span>
      <div className="us-account-text">
        <b>{who.name || who.account}</b>
        <span>
          {who.account || "unbekannt"}
          {who.short ? `, ${who.short}` : ""}
        </span>
        <span>{kind}</span>
      </div>
      <button type="button" className="sg-btn sg-btn--secondary" disabled={who.alone} onClick={() => void switchUser()}>
        Benutzer wechseln …
      </button>
    </div>
  );
}

export function UsersBlock({ stage }: { stage: UsersStage }) {
  const list = stage.draft ?? stage.saved;
  if (list === null) return <div className="st-empty">Lädt …</div>;
  const off = !stage.may;
  return (
    <div className="us-table-wrap">
      <table className="us-table">
        <thead>
          <tr>
            <th>Name</th>
            <th className="is-short">Kürzel</th>
            <th>Windows-Konto</th>
            {ROLES.map((r) => (
              <th key={r.role} className="is-role">
                {r.short}
              </th>
            ))}
            <th className="is-act" aria-label="Entfernen" />
          </tr>
        </thead>
        <tbody>
          {list.map((u, i) => (
            <tr key={i}>
              <td>
                <input className="sg-input" value={u.name} disabled={off} aria-label={`Name in Zeile ${i + 1}`} onChange={(e) => stage.set(setField(list, i, "name", e.target.value))} />
              </td>
              <td className="is-short">
                <input className="sg-input" value={u.short} maxLength={4} disabled={off} aria-label={`Kürzel von ${u.name}`} onChange={(e) => stage.set(setField(list, i, "short", e.target.value))} />
              </td>
              <td>
                <input className="sg-input sg-mono" value={u.account} disabled={off} aria-label={`Windows-Konto von ${u.name}`} onChange={(e) => stage.set(setField(list, i, "account", e.target.value))} />
              </td>
              {ROLES.map((r) => (
                <td key={r.role} className="is-role">
                  <input type="checkbox" checked={has(u, r.role)} disabled={off} aria-label={`${u.name}: ${r.label}`} onChange={(e) => stage.set(setRole(list, i, r.role, e.target.checked))} />
                </td>
              ))}
              <td className="is-act">
                <button type="button" className="st-icon" disabled={off} aria-label={`${u.name || "Zeile"} entfernen`} title="Entfernen" onClick={() => stage.set(removeUser(list, i))}>
                  <Trash size={14} />
                </button>
              </td>
            </tr>
          ))}
          {list.length === 0 && (
            <tr>
              <td colSpan={4 + ROLES.length} className="us-none">
                Noch keine Benutzer
              </td>
            </tr>
          )}
        </tbody>
      </table>
      <button type="button" className="sg-btn sg-btn--secondary us-add" disabled={off} onClick={() => stage.set(addUser(list))}>
        <Plus size={14} /> Benutzer hinzufügen
      </button>
    </div>
  );
}
