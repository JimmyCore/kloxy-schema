// The parties of the project in the project popover: who takes part in which role, added from the address book and
// removed again, each one undo step.

import { X } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import type { CommandOut } from "../ipc";
import { openPanel } from "../shell/panels/index";
import { findCompanies, ROLES, type AddressBook, type PartyRow } from "./addressBook";
import { proj } from "./ipc";
import { changeHooks } from "./sync";
import "./addressBook.css";

export function Parties({ busy, run }: { busy: boolean; run: (f: () => Promise<CommandOut>) => Promise<void> }) {
  const [rows, setRows] = useState<PartyRow[]>([]);
  const [book, setBook] = useState<AddressBook | null>(null);
  const [role, setRole] = useState("installer");
  const [company, setCompany] = useState("");
  const [contacts, setContacts] = useState<string[]>([]);
  const load = async () => {
    setRows(await proj.parties().catch(() => []));
    setBook(await proj.book().catch(() => null));
  };
  useEffect(() => {
    void load();
    const hook = () => void load();
    changeHooks.push(hook);
    return () => {
      const i = changeHooks.indexOf(hook);
      if (i >= 0) changeHooks.splice(i, 1);
    };
  }, []);
  const people = book?.companies.find((c) => c.key === company)?.people ?? [];
  const add = async () => {
    await run(() => proj.partyAdd(role, company, contacts));
    setCompany("");
    setContacts([]);
    await load();
  };
  return (
    <>
      <div className="sg-section">Beteiligte</div>
      {rows.map((r) => (
        <div key={r.id} className="sg-party" title={[r.company, r.place, ...r.contacts].filter(Boolean).join(", ")}>
          <span className="sg-muted">{r.role_label}</span>
          <span>
            {r.company}
            {r.contacts.length > 0 && <span className="sg-muted">: {r.contacts.join(", ")}</span>}
          </span>
          <button
            type="button"
            className="sg-btn sg-btn--icon"
            aria-label={`${r.role_label} ${r.company} entfernen`}
            disabled={busy}
            onClick={() => void run(() => proj.partyRemove(r.id)).then(load)}
          >
            <X size={12} />
          </button>
        </div>
      ))}
      <div className="sg-party-add">
        <select className="sg-input" value={role} aria-label="Rolle" onChange={(e) => setRole(e.target.value)}>
          {ROLES.map(([code, label]) => (
            <option key={code} value={code}>
              {label}
            </option>
          ))}
        </select>
        <select
          className="sg-input"
          value={company}
          aria-label="Firma aus dem Adressbuch"
          onChange={(e) => {
            if (e.target.value === "\u0000book") return openPanel("proj.addressbook");
            setCompany(e.target.value);
            setContacts([]);
          }}
        >
          <option value="">{book?.companies.length ? "Firma wählen …" : "Adressbuch ist leer"}</option>
          {book &&
            findCompanies(book, "").map((c) => (
              <option key={c.key} value={c.key}>
                {[c.company.name, c.company.address.place].filter(Boolean).join(", ")}
              </option>
            ))}
          <option value={"\u0000book"}>Adressbuch öffnen …</option>
        </select>
        <button type="button" className="sg-btn sg-btn--secondary" disabled={busy || !company} onClick={() => void add()}>
          Hinzufügen
        </button>
      </div>
      {people.length > 0 && (
        <div className="sg-prj-acts" role="group" aria-label="Kontakte">
          {people.map((p) => (
            <label key={p.key} className="sg-cb">
              <input type="checkbox" checked={contacts.includes(p.key)} onChange={(e) => setContacts(e.target.checked ? [...contacts, p.key] : contacts.filter((k) => k !== p.key))} />
              {p.name}
            </label>
          ))}
        </div>
      )}
    </>
  );
}
