// The company's address book and the parties of the project, as the core sends them (`kxproject::addressbook`,
// `kxcore::parties`), and what the window does with them without the core: search, a new empty company, the line of a
// company. Pure functions, tested in node (tests/addressBook.test.ts).

export interface Address {
  street: string;
  postcode: string;
  place: string;
  region: string;
  country: string;
}

export interface Company {
  name: string;
  legal_form: string;
  uid: string;
  address: Address;
  phone: string;
  email: string;
  web: string;
  iban: string;
  erp_number: string;
  master_key: string;
}

export interface BookPerson {
  key: string;
  name: string;
  function: string;
  email: string;
  phone: string;
}

export interface BookCompany {
  key: string;
  company: Company;
  people: BookPerson[];
}

export interface AddressBook {
  companies: BookCompany[];
}

export interface BookOut {
  message: string;
  book: AddressBook;
  key: string;
  merged: { added: number; completed: number; people: number } | null;
}

/** A party of the open project (`kxcore::parties::PartyRow`). */
export interface PartyRow {
  id: string;
  role: string;
  role_label: string;
  company: string;
  place: string;
  contacts: string[];
  linked: boolean;
}

/** The roles of a party, as `kxproject::PartyRole` (code, label); the test compares both. */
export const ROLES: [string, string][] = [
  ["client", "Bauherr"],
  ["client-representative", "Bauherrenvertretung"],
  ["general-contractor", "Generalunternehmer"],
  ["architect", "Architekt"],
  ["planner", "Fachplaner"],
  ["installer", "Installateur"],
  ["cabinet-builder", "Schaltanlagenbauer"],
  ["supplier", "Lieferant"],
  ["utility", "Netzbetreiber"],
  ["fire-safety", "Brandschutz"],
  ["operator", "Betreiber"],
  ["own", "Eigene Firma"],
];

export const emptyCompany = (): BookCompany => ({
  key: "",
  company: { name: "", legal_form: "", uid: "", address: { street: "", postcode: "", place: "", region: "", country: "CH" }, phone: "", email: "", web: "", iban: "", erp_number: "", master_key: "" },
  people: [],
});

export const emptyPerson = (): BookPerson => ({ key: "", name: "", function: "", email: "", phone: "" });

/** The companies whose name, place, UID, ERP number or people contain every word of `query`, by name (as the core). */
export function findCompanies(book: AddressBook, query: string): BookCompany[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const text = (c: BookCompany) => [c.company.name, c.company.address.place, c.company.uid, c.company.erp_number, ...c.people.map((p) => p.name)].join(" ").toLowerCase();
  return book.companies.filter((c) => words.every((w) => text(c).includes(w))).sort((a, b) => a.company.name.localeCompare(b.company.name, "de"));
}

/** «Elektro Muster AG, Bern» */
export const companyLine = (c: BookCompany) => [c.company.name || "(ohne Name)", c.company.address.place].filter(Boolean).join(", ");

/** Has the company in the form changed against the book? */
export const edited = (book: AddressBook, c: BookCompany | null) => !!c && JSON.stringify(book.companies.find((x) => x.key === c.key) ?? emptyCompany()) !== JSON.stringify(c);

/** Why the company cannot be saved, or empty. */
export const saveProblem = (c: BookCompany) => (!c.company.name.trim() ? "Eine Firma braucht einen Namen." : c.people.some((p) => !p.name.trim()) ? "Jede Person braucht einen Namen." : "");
