// Window "Adressbuch": the companies of the company folder with their people, kept once for every project. Left the
// companies (search), right the chosen one to edit; import from vCard, CSV or Excel. Saving brings the open project up
// to the book; other projects follow when they open.

import { open } from "@tauri-apps/plugin-dialog";
import { Plus, Trash } from "@phosphor-icons/react";
import { useEffect, useMemo, useState } from "react";
import { closePanel } from "../../shell/panels/index";
import { store } from "../../state";
import { Row } from "../PageDialogs";
import { companyLine, edited, emptyCompany, emptyPerson, findCompanies, saveProblem, type AddressBook, type BookCompany, type BookPerson } from "../addressBook";
import { proj } from "../ipc";
import { Btn, Note, Section, useAction, Win } from "../projectUi";
import { refreshProject } from "../sync";
import "../addressBook.css";

export function AddressBookPanel() {
  const [book, setBook] = useState<AddressBook | null>(null);
  const [query, setQuery] = useState("");
  const [cur, setCur] = useState<BookCompany | null>(null);
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const b = await proj.book();
      setBook(b);
      const first = findCompanies(b, "")[0];
      setCur(first ? structuredClone(first) : null);
    });
  }, []);
  const shown = useMemo(() => (book ? findCompanies(book, query) : []), [book, query]);
  const dirty = !!book && edited(book, cur);
  const problem = cur ? saveProblem(cur) : "";

  const pick = (c: BookCompany) => {
    if (dirty && !window.confirm("Die Änderungen an der Firma verwerfen?")) return;
    setCur(structuredClone(c));
    setNote("");
    setErr("");
  };
  const done = (o: { message: string; book: AddressBook }, key: string) => {
    setBook(o.book);
    const c = o.book.companies.find((x) => x.key === key);
    setCur(c ? structuredClone(c) : null);
    setNote(o.message);
    store.set({ message: o.message });
    // the open project followed: the project popover reads it again
    refreshProject();
  };
  const save = () =>
    run(async () => {
      if (!cur) return;
      const o = await proj.bookSet(cur.key, cur);
      done(o, o.key);
    });
  const remove = () =>
    run(async () => {
      if (!cur?.key || !window.confirm(`«${cur.company.name}» aus dem Adressbuch entfernen? Projekte, die die Firma verwenden, behalten ihre Angaben.`)) return;
      const o = await proj.bookRemove(cur.key);
      done(o, findCompanies(o.book, "")[0]?.key ?? "");
    });
  const importFile = () =>
    run(async () => {
      const file = await open({ multiple: false, title: "Adressen einlesen", filters: [{ name: "Adressen", extensions: ["vcf", "csv", "txt", "tsv", "xlsx", "xlsm"] }] });
      if (!file || Array.isArray(file)) return;
      const o = await proj.bookImport(file);
      done(o, cur?.key ?? findCompanies(o.book, "")[0]?.key ?? "");
    });

  const set = (patch: Partial<BookCompany["company"]>) => cur && setCur({ ...cur, company: { ...cur.company, ...patch } });
  const setAddr = (patch: Partial<BookCompany["company"]["address"]>) => cur && set({ address: { ...cur.company.address, ...patch } });
  const setPerson = (i: number, patch: Partial<BookPerson>) => cur && setCur({ ...cur, people: cur.people.map((p, j) => (j === i ? { ...p, ...patch } : p)) });
  const text = (label: string, value: string, on: (v: string) => void, mono?: boolean) => (
    <Row label={label}>
      <input className={`sg-input${mono ? " sg-mono" : ""}`} value={value} aria-label={label} onChange={(e) => on(e.target.value)} />
    </Row>
  );

  return (
    <Win
      title="Adressbuch"
      width={900}
      height={560}
      bare
      hint={note || undefined}
      error={err || (dirty ? problem : "")}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={() => void importFile()} disabled={busy} title="Firmen und Personen aus vCard (.vcf), CSV oder Excel; Bestehendes wird nur ergänzt">Einlesen …</Btn>
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || !cur || !dirty || !!problem} onClick={() => void save()}>Speichern</Btn>
        </>
      }
    >
      <div className="sg-book">
        <div className="sg-book-list">
          <div className="sg-book-search">
            <input className="sg-input" value={query} placeholder="Suchen" aria-label="Im Adressbuch suchen" onChange={(e) => setQuery(e.target.value)} />
            <button type="button" className="sg-btn sg-btn--icon" aria-label="Neue Firma" title="Neue Firma" disabled={busy} onClick={() => pick(emptyCompany())}>
              <Plus size={14} />
            </button>
          </div>
          <div className="sg-book-rows" role="listbox" aria-label="Firmen">
            {shown.map((c) => (
              <div key={c.key} role="option" aria-selected={cur?.key === c.key} className={`sg-book-row${cur?.key === c.key ? " is-on" : ""}`} title={companyLine(c)} onClick={() => pick(c)}>
                <span>{c.company.name}</span>
                <span className="sg-muted">{c.company.address.place}</span>
              </div>
            ))}
            {book && !shown.length && <Note>{book.companies.length ? "Nichts gefunden." : "Noch leer: «Einlesen …» oder + für eine neue Firma."}</Note>}
          </div>
        </div>
        <div className="sg-book-form sg-dlg-body">
          {!cur ? (
            <Note>{book ? "Keine Firma gewählt." : "Adressbuch wird geladen …"}</Note>
          ) : (
            <>
              <Section>{cur.key ? `Firma ${cur.key}` : "Neue Firma"}</Section>
              {text("Name", cur.company.name, (v) => set({ name: v }))}
              {text("Rechtsform", cur.company.legal_form, (v) => set({ legal_form: v }))}
              {text("UID / MWST-Nr.", cur.company.uid, (v) => set({ uid: v }), true)}
              {text("Strasse", cur.company.address.street, (v) => setAddr({ street: v }))}
              <Row label="PLZ, Ort">
                <div style={{ display: "grid", gridTemplateColumns: "80px 1fr 60px 60px", gap: 6 }}>
                  <input className="sg-input sg-mono" value={cur.company.address.postcode} aria-label="PLZ" onChange={(e) => setAddr({ postcode: e.target.value })} />
                  <input className="sg-input" value={cur.company.address.place} aria-label="Ort" onChange={(e) => setAddr({ place: e.target.value })} />
                  <input className="sg-input" value={cur.company.address.region} aria-label="Kanton" title="Kanton oder Region" placeholder="Kt." onChange={(e) => setAddr({ region: e.target.value })} />
                  <input className="sg-input" value={cur.company.address.country} aria-label="Land" title="Land (CH, DE …)" placeholder="Land" onChange={(e) => setAddr({ country: e.target.value })} />
                </div>
              </Row>
              {text("Telefon", cur.company.phone, (v) => set({ phone: v }), true)}
              {text("E-Mail", cur.company.email, (v) => set({ email: v }))}
              {text("Web", cur.company.web, (v) => set({ web: v }))}
              {text("IBAN", cur.company.iban, (v) => set({ iban: v }), true)}
              {text("ERP-Nummer", cur.company.erp_number, (v) => set({ erp_number: v }), true)}
              <Section>Personen</Section>
              <div className="sg-book-people">
                {cur.people.map((p, i) => (
                  <div key={p.key || `neu-${i}`} className="sg-book-person">
                    <input className="sg-input" value={p.name} placeholder="Name" aria-label="Name" onChange={(e) => setPerson(i, { name: e.target.value })} />
                    <input className="sg-input" value={p.function} placeholder="Funktion" aria-label="Funktion" onChange={(e) => setPerson(i, { function: e.target.value })} />
                    <input className="sg-input" value={p.email} placeholder="E-Mail" aria-label="E-Mail" onChange={(e) => setPerson(i, { email: e.target.value })} />
                    <input className="sg-input sg-mono" value={p.phone} placeholder="Telefon" aria-label="Telefon" onChange={(e) => setPerson(i, { phone: e.target.value })} />
                    <button type="button" className="sg-btn sg-btn--icon" aria-label={`${p.name || "Person"} entfernen`} onClick={() => setCur({ ...cur, people: cur.people.filter((_, j) => j !== i) })}>
                      <Trash size={13} />
                    </button>
                  </div>
                ))}
                <div>
                  <Btn onClick={() => setCur({ ...cur, people: [...cur.people, emptyPerson()] })}>Person hinzufügen</Btn>
                  {cur.key && (
                    <span style={{ float: "right" }}>
                      <Btn danger disabled={busy} onClick={() => void remove()}>Firma entfernen</Btn>
                    </span>
                  )}
                </div>
              </div>
            </>
          )}
        </div>
      </div>
    </Win>
  );
}
