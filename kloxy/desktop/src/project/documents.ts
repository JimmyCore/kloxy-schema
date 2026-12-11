// Documents of the project and their issue in the window «Dokumente» (as `kxcore::documents`). Pure functions, tested
// in node (desktop/tests/documents.test.ts).

export type Release = "draft" | "checked" | "released";
export type Purpose = "approval" | "execution" | "as-built" | "information";
export type DocumentKind = "sheet" | "list" | "report" | "other";

export interface IssuedTo {
  party: string;
  revision: string;
  date: string;
  purpose: string;
  outdated: boolean;
}

export interface DocumentRow {
  id: string;
  number: string;
  title: string;
  kind: DocumentKind;
  dcc: string;
  plant: string;
  revision: string;
  release: Release;
  release_label: string;
  issued: IssuedTo[];
}

export interface IssueRow {
  id: string;
  name: string;
  to: string;
  documents: number;
}

export interface DocumentsOut {
  has_project: boolean;
  documents: DocumentRow[];
  issues: IssueRow[];
  parties: [string, string][];
  kinds: [DocumentKind, string][];
  releases: [Release, string][];
  purposes: [Purpose, string][];
}

export interface DocumentIn {
  number: string;
  title: string;
  kind: DocumentKind;
  dcc: string;
  revision: string;
  release: Release;
}

export const documentIn = (d: DocumentRow): DocumentIn => ({ number: d.number, title: d.title, kind: d.kind, dcc: d.dcc, revision: d.revision, release: d.release });

/** What a party holds of a document, for one cell of the list: `B`, `B (alt, jetzt C)`, `o. Rev.` for a sheet without a revision, or `–` for nothing. */
export function heldBy(d: DocumentRow, party: string): string {
  const x = d.issued.find((i) => i.party === party);
  if (!x) return "–";
  const rev = x.revision || "o. Rev.";
  return x.outdated ? `${rev} (alt, jetzt ${d.revision || "–"})` : rev;
}

/** The parties that hold something, in the order of the list of parties. */
export function holders(data: DocumentsOut): string[] {
  const held = new Set(data.documents.flatMap((d) => d.issued.map((i) => i.party)));
  return data.parties.map(([, label]) => label).filter((l) => held.has(l));
}

/** How many documents a party holds in an old revision. */
export const outdatedFor = (data: DocumentsOut, party: string): number => data.documents.filter((d) => d.issued.some((i) => i.party === party && i.outdated)).length;

/** Whether the chosen documents may go for the purpose: what is not released goes only for approval or information. */
export function issueProblem(docs: DocumentRow[], purpose: Purpose): string {
  if (!docs.length) return "Keine Dokumente gewählt.";
  if (purpose === "approval" || purpose === "information") return "";
  const open = docs.filter((d) => d.release !== "released");
  return open.length ? `${open.map((d) => d.number).join(", ")} ${open.length === 1 ? "ist" : "sind"} nicht freigegeben.` : "";
}
