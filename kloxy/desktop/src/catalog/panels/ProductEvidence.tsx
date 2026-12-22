import { useState } from "react";
import { Row } from "../../project/PageDialogs";
import { checklist, complete, measurement, millivolts, roles, type Fact, type EvidenceEdit, type RecordRow } from "../evidence";
import type { ProductInput } from "../ipc";

type Props = { product: ProductInput; records: RecordRow[]; update: (edit: EvidenceEdit) => void };

export function ProductEvidence({ product, records, update }: Props) {
  const { add, review } = product.evidence_edit ?? { add: [], review: [] };
  const [series, setSeries] = useState("");
  const [market, setMarket] = useState("");
  const [revision, setRevision] = useState("");
  const [source, setSource] = useState<string | null>(null);
  const [page, setPage] = useState("");
  const [field, setField] = useState<Fact["field"]>("endpoint");
  const [kind, setKind] = useState<Extract<Fact, { field: "endpoint" }>["kind"]>("lead");
  const [current, setCurrent] = useState<Extract<Fact, { field: "supply" }>["current"]>("ac_dc");
  const [role, setRole] = useState("other");
  const [fn, setFn] = useState("");
  const [value, setValue] = useState("");
  const [high, setHigh] = useState("");
  const [unit, setUnit] = useState("");
  const variant = { maker: product.maker.trim(), order: product.order_number?.trim() ?? "", series: series.trim(), market: market.trim(), revision: revision.trim() };
  const document = (source ?? product.datasheet).trim();
  const name = value.trim();
  const func = fn.trim();
  const fact = (): Fact => {
    switch (field) {
      case "endpoint": return { field, kind, name, role, function: func };
      case "supply": return { field, millivolts: millivolts(value), current };
      case "protocol": return { field, name };
      case "signal": return { field, function: func, code: name };
      case "scaling": return { field, function: func, low: measurement(value), high: measurement(high), unit: unit.trim() };
    }
  };
  const entry = { variant, source: document, page: measurement(page), fact: fact() };
  const ready = Object.values(variant).every(Boolean) && document && Number.isSafeInteger(entry.page) && entry.page > 0 && entry.page <= 0xffffffff && complete(entry.fact);
  const text = (label: string, v: string, set: (v: string) => void, hint = "") => (
    <Row label={label}><input className="sg-input" value={v} aria-label={label} placeholder={hint} onChange={e => set(e.target.value)} /></Row>
  );
  const rows = checklist(records, review, add);
  return (
    <details data-testid="product-evidence">
      <summary>Variantenbelege ({rows.length})</summary>
      <p>Einzelne Angaben mit der Quelle abgleichen. Die Prüfung gilt nur für diese Revision. Eine Variante braucht eine eigene Anschlusszuordnung.</p>
      {(add.length > 0 || review.length > 0) && <p role="status">{add.length} neue Angaben und {review.length} Prüfungen vorgemerkt. Automatische Zuordnung nach Klemmenreihenfolge ist für Varianten gesperrt.</p>}
      {rows.map(({ item, text, pending, reviewer, checked }, i) => (
        <div key={i} style={{ padding: 4, overflowWrap: "anywhere" }}>
          {pending ? <button type="button" className="sg-btn" onClick={() => update({ add: add.filter(a => a !== item), review })}>Entfernen</button>
            : reviewer ? <b>Geprüft von {reviewer}</b>
            : <label><input type="checkbox" checked={checked} aria-label={"Geprüft · " + text}
              onChange={e => update({ add, review: e.target.checked ? [...review, item] : review.filter(r => r !== item) })} /> Geprüft</label>}
          {" "}{text}
        </div>
      ))}
      {text("Serie", series, setSeries)}
      {text("Markt", market, setMarket, "CH")}
      {text("Revision", revision, setRevision)}
      {text("Quelle", source ?? product.datasheet, setSource)}
      {text("Seite", page, setPage)}
      <Row label="Angabe">
        <select className="sg-input" aria-label="Angabe" value={field} onChange={e => { setField(e.target.value as Fact["field"]); setValue(""); }}>
          <option value="endpoint">Anschluss</option><option value="supply">Speisung</option>
          <option value="signal">Signal</option><option value="scaling">Skalierung</option><option value="protocol">Schnittstelle</option>
        </select>
      </Row>
      {field === "endpoint" && <>
        <Row label="Anschlussart"><select className="sg-input" aria-label="Anschlussart" value={kind} onChange={e => setKind(e.target.value as typeof kind)}>
          <option value="lead">Ader</option><option value="terminal">Klemme</option><option value="pin">Pin</option><option value="port">Port</option>
        </select></Row>
        <Row label="Geräterolle"><select className="sg-input" aria-label="Geräterolle" value={role} onChange={e => setRole(e.target.value)}>
          {Object.entries(roles).map(([id, title]) => <option key={id} value={id}>{title}</option>)}
        </select></Row>
      </>}
      {field === "supply" && <Row label="Stromart"><select className="sg-input" aria-label="Stromart" value={current} onChange={e => setCurrent(e.target.value as typeof current)}>
        <option value="ac_dc">AC/DC</option><option value="ac">AC</option><option value="dc">DC</option>
      </select></Row>}
      {field !== "protocol" && field !== "supply" && text("Funktion", fn, setFn, "Y, U, G0")}
      {text(({ endpoint: "Kennung", supply: "Spannung (V)", signal: "Signalcode", scaling: "Anfang", protocol: "Protokoll" })[field], value, setValue, field === "signal" ? "2-10V" : "")}
      {field === "scaling" && <>{text("Ende", high, setHigh)}{text("Einheit", unit, setUnit)}</>}
      <button type="button" className="sg-btn" disabled={!ready} onClick={() => { update({ review, add: [...add, entry] }); setValue(""); }}>Angabe vormerken</button>
      <p>Hersteller und Bestellnummer werden vom Produkt übernommen. Neue Belege zuerst speichern und danach zur Prüfung erneut öffnen.</p>
    </details>
  );
}
