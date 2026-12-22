// The product form of the catalog window: article data, technical data of the aggregate type, connection picture.

import { ProductEvidence } from "./ProductEvidence";
import { useEffect, useState } from "react";
import { Row } from "../../project/PageDialogs";
import { Btn, Section, useAction, Win } from "../../project/projectUi";
import { toNum } from "../../shell/form";
import { settingsIpc } from "../../settings/ipc";
import { listSetting } from "../../settings/settingsLogic";
import { cat, STATUS_LABEL, type CatList, type ProductInput, type Status } from "../ipc";
import { numText, paramLabel, productHint, productProblem, productTitle, productToSave, savedMessage, withData } from "../catalogLogic";
import { STATUSES, WIN_H, WIN_W } from "./shared";


export function ProductForm({ data, initial, onBack }: { data: CatList | null; initial: ProductInput; onBack: (message?: string) => void }) {
  const [f, setF] = useState<ProductInput>(initial);
  const [price, setPrice] = useState(numText(initial.price));
  const [va, setVa] = useState(numText(initial.va));
  const [confirm, setConfirm] = useState(false);
  const [signals, setSignals] = useState<string[]>([]);
  useEffect(() => {
    settingsIpc.list(false, "signal").then((defs) => setSignals(listSetting(defs, "catalog.signal_kinds"))).catch(() => {});
  }, []);
  const { err, busy, run } = useAction();
  const isNew = !initial.id;
  const type = data?.types.find((t) => t.id === f.aggregate_type);
  const set = (patch: Partial<ProductInput>) => setF({ ...f, ...patch });
  const input = (): ProductInput => productToSave(f, price, va, isNew, toNum);
  const problem = productProblem(f.typ, price, va, toNum);

  const go = () =>
    run(async () => {
      const r = await cat.save(input());
      onBack(savedMessage(f, r));
    });
  const remove = (hard: boolean) =>
    run(async () => {
      const m = await cat.remove(initial.id, hard);
      onBack(m);
    });
  const dataSet = (key: string, v: string) => set({ data: withData(f.data, key, v) });

  return (
    <Win
      title={productTitle(isNew, initial)}
      width={WIN_W}
      height={WIN_H}
      hint={productHint(isNew, initial)}
      error={err || problem}
      onClose={() => onBack()}
      footer={
        <>
          {!isNew && f.status !== "deprecated" && (
            <Btn danger={confirm} disabled={busy} onClick={() => (confirm ? void remove(false) : setConfirm(true))} title="Das Produkt bleibt für alte Projekte erhalten, wird aber nicht mehr angeboten">{confirm ? "Wirklich abkündigen?" : "Abkündigen"}</Btn>
          )}
          {!isNew && initial.status === "draft" && <Btn danger disabled={busy} onClick={() => void remove(true)} title="Nur ein Entwurf lässt sich endgültig löschen">Endgültig löschen</Btn>}
          <span style={{ marginRight: "auto" }} />
          <Btn onClick={() => onBack()}>Abbrechen</Btn>
          <Btn primary disabled={busy || !!problem} onClick={() => void go()}>Speichern</Btn>
        </>
      }
    >
      <Section>Artikel</Section>
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr" }}>
        <Row label="Hersteller"><input className="sg-input" autoFocus value={f.maker} aria-label="Hersteller" onChange={(e) => set({ maker: e.target.value })} /></Row>
        <Row label="Typ"><input className="sg-input" value={f.typ} aria-label="Typ" onChange={(e) => set({ typ: e.target.value })} /></Row>
        <Row label="Aggregattyp">
          <select className="sg-input" value={f.aggregate_type} aria-label="Aggregattyp" onChange={(e) => set({ aggregate_type: e.target.value, data: {} })}>
            <option value="">ohne (Elektroartikel)</option>
            {!type && f.aggregate_type && <option value={f.aggregate_type}>{f.aggregate_type}</option>}
            {(data?.types ?? []).map((t) => <option key={t.id} value={t.id}>{t.code} {t.name}</option>)}
          </select>
        </Row>
        <Row label="Status">
          <select className="sg-input" value={f.status ?? "draft"} aria-label="Status" onChange={(e) => set({ status: e.target.value as Status })}>
            {STATUSES.map((s) => <option key={s} value={s}>{STATUS_LABEL[s]}</option>)}
          </select>
        </Row>
        <Row label="Artikel-Nr."><input className="sg-input sg-mono" value={f.article_no} aria-label="Artikelnummer" onChange={(e) => set({ article_no: e.target.value })} /></Row>
        <Row label="Herstellerbestellnummer"><input className="sg-input sg-mono" value={f.order_number ?? ""} aria-label="Herstellerbestellnummer" onChange={(e) => set({ order_number: e.target.value })} /></Row>
        <Row label="GTIN"><input className="sg-input sg-mono" inputMode="numeric" value={f.gtin ?? ""} aria-label="GTIN" onChange={(e) => set({ gtin: e.target.value })} /></Row>
        <Row label="Lieferant"><input className="sg-input" value={f.supplier} aria-label="Lieferant" onChange={(e) => set({ supplier: e.target.value })} /></Row>
        <Row label="Preis"><input className="sg-input sg-mono" value={price} inputMode="decimal" aria-label="Preis" onChange={(e) => setPrice(e.target.value)} /></Row>
        <Row label="ETIM-Klasse"><input className="sg-input sg-mono" value={f.etim} placeholder="EC000000" aria-label="ETIM-Klasse" onChange={(e) => set({ etim: e.target.value })} /></Row>
      </div>
      <Row label="Datenblatt"><input className="sg-input" value={f.datasheet} placeholder="Link oder Pfad" aria-label="Datenblatt" onChange={(e) => set({ datasheet: e.target.value })} /></Row>

      <ProductEvidence product={f} records={data?.products.find(p => p.id === initial.id)?.evidence ?? []} update={evidence_edit => set({ evidence_edit })} />

      {type && type.params.length > 0 && (
        <>
          <Section>Technische Daten ({type.name})</Section>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr" }}>
            {type.params.map((p) => (
              <Row key={p.key} label={paramLabel(p)}>
                {p.choices && p.choices.length > 0 ? (
                  <select className="sg-input" value={f.data[p.key] ?? ""} aria-label={p.label} onChange={(e) => dataSet(p.key, e.target.value)}>
                    <option value="">–</option>
                    {p.choices.map((c) => <option key={c} value={c}>{c}</option>)}
                  </select>
                ) : (
                  <input className="sg-input sg-mono" value={f.data[p.key] ?? ""} aria-label={p.label} onChange={(e) => dataSet(p.key, e.target.value)} />
                )}
              </Row>
            ))}
          </div>
        </>
      )}

      <Section>Anschlussbild</Section>
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr" }}>
        <Row label="Signal">
          <input className="sg-input" list="cat-signals" value={f.signal} aria-label="Signal" onChange={(e) => set({ signal: e.target.value })} />
          <datalist id="cat-signals">{signals.map((s) => <option key={s} value={s} />)}</datalist>
        </Row>
        <Row label="Speisung"><input className="sg-input" value={f.supply} placeholder="24 V AC/DC" aria-label="Speisung" onChange={(e) => set({ supply: e.target.value })} /></Row>
        <Row label="Leistung VA"><input className="sg-input sg-mono" value={va} inputMode="decimal" aria-label="Leistung in VA" onChange={(e) => setVa(e.target.value)} /></Row>
        <Row label="Messbereich"><input className="sg-input" value={f.range} placeholder="-50…150 °C" aria-label="Messbereich" onChange={(e) => set({ range: e.target.value })} /></Row>
        <Row label="Symbol"><input className="sg-input sg-mono" value={f.symbol} placeholder="ETR016" aria-label="Schaltplan-Symbol" onChange={(e) => set({ symbol: e.target.value })} /></Row>
        <Row label="Klemmen"><input className="sg-input sg-mono" value={f.terminals} placeholder="1:+24 V, 2:GND, 3:Signal" aria-label="Klemmen" onChange={(e) => set({ terminals: e.target.value })} /></Row>
      </div>
    </Win>
  );
}
