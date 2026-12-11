// Window «Offerten»: the offers of the project. Left the offers, right the chosen one: head, positions with quantities
// counted in the schematic and prices from the article master while it is a draft, frozen when it is sent; a sent offer
// shows what changed in the schematic since, the basis for a change order. Every change is one undo step.

import { Plus, Trash } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import type { CommandOut } from "../../ipc";
import { closePanel } from "../../shell/panels/index";
import { onFocus, takeFocus } from "../focus";
import { proj } from "../ipc";
import { countLabel, emptyPosition, money, offerIn, offerProblem, parseMoney, parsePercent, parseQuantity, percent, type Counted, type OfferIn, type OffersOut, type OfferView, type OrderStatus, type PositionIn } from "../offers";
import { afterChange, Btn, Note, Section, useAction, Win } from "../projectUi";
import "../addressBook.css";
import "../buildings.css";
import "../offers.css";

/** A number field that keeps what is typed until it reads as a value. */
function NumberField({ label, value, show, parse, on, edit }: { label: string; value: number; show: (v: number) => string; parse: (t: string) => number | null; on: (v: number) => void; edit: boolean }) {
  const [t, setT] = useState(show(value));
  useEffect(() => setT(show(value)), [value]);
  const bad = parse(t) === null;
  return (
    <label className="sg-bld-row">
      <span>{label}</span>
      <input
        className={`sg-input sg-mono${bad ? " is-bad" : ""}`}
        value={t}
        aria-label={label}
        disabled={!edit}
        onChange={(e) => setT(e.target.value)}
        onBlur={() => {
          const v = parse(t);
          if (v !== null) on(v);
          else setT(show(value));
        }}
      />
    </label>
  );
}

export function OffersPanel() {
  const [data, setData] = useState<OffersOut | null>(null);
  const [cur, setCur] = useState<string | null>(null);
  const [view, setView] = useState<OfferView | null>(null);
  const [draft, setDraft] = useState<OfferIn | null>(null);
  const [sel, setSel] = useState(0);
  const [customer, setCustomer] = useState("");
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();

  const load = async (id: string | null) => {
    const d = await proj.offers();
    setData(d);
    if (!customer && d.parties[0]) setCustomer(d.parties[0][0]);
    if (id && d.orders.some((o) => o.id === id)) {
      setCur(id);
      setView(null);
      setDraft(null);
      return;
    }
    const pick = id && d.offers.some((o) => o.id === id) ? id : (d.offers[0]?.id ?? null);
    setCur(pick);
    if (pick) {
      const v = await proj.offer(pick);
      setView(v);
      setDraft(offerIn(v));
      setSel((s) => Math.min(s, Math.max(0, v.positions.length - 1)));
    } else {
      setView(null);
      setDraft(null);
    }
  };
  useEffect(() => {
    void run(() => load(takeFocus(["offer", "order"])));
    return onFocus(["offer", "order"], (id) => void run(() => load(id)));
  }, []);

  const dirty = !!view && !!draft && JSON.stringify(offerIn(view)) !== JSON.stringify(draft);
  const problem = draft && dirty ? offerProblem(draft) : "";

  /** Runs a change, shows its message and reads the offers again, keeping `keep` chosen (else the newest). */
  const change = (f: () => Promise<CommandOut>, keep: string | null = cur) =>
    run(async () => {
      const r = await f();
      await afterChange(r);
      setNote(r.ok ? r.message : "");
      if (!r.ok) setErr(r.message);
      await load(keep);
    });
  const pick = (id: string) => {
    if (dirty && !window.confirm("Die Änderungen an der Offerte verwerfen?")) return;
    setNote("");
    setErr("");
    void run(() => load(id));
  };

  const setHead = (patch: Partial<OfferIn>) => draft && setDraft({ ...draft, ...patch });
  const setPos = (patch: Partial<PositionIn>) => draft && setDraft({ ...draft, positions: draft.positions.map((p, i) => (i === sel ? { ...p, ...patch } : p)) });
  const pos = draft?.positions[sel];
  const edit = !!view?.editable;
  const counted = data?.counted ?? [];
  const plants = data?.plants ?? [];
  const diffAt = (i: number) => view?.diffs.find((d) => d.index === i);
  const order = data?.orders.find((o) => o.id === cur);
  const erp = (f: () => Promise<string | { message: string }>) =>
    run(async () => {
      const r = await f();
      setNote(typeof r === "string" ? r : r.message);
      await load(cur);
    });

  const text = (label: string, value: string, on: (v: string) => void, opts?: { mono?: boolean; placeholder?: string }) => (
    <label className="sg-bld-row">
      <span>{label}</span>
      <input className={`sg-input${opts?.mono ? " sg-mono" : ""}`} value={value} placeholder={opts?.placeholder} aria-label={label} disabled={!edit} onChange={(e) => on(e.target.value)} />
    </label>
  );
  return (
    <Win
      title="Offerten und Aufträge"
      width={1120}
      height={680}
      bare
      hint={note || undefined}
      error={err || problem}
      onClose={closePanel}
      footer={
        <>
          {view && edit && (
            <>
              <Btn danger disabled={busy} onClick={() => window.confirm(`Offerte ${view.number} V${view.version} entfernen?`) && void change(() => proj.offerRemove(view.id), null)}>
                Entfernen
              </Btn>
              <Btn disabled={busy || dirty} title="Je Anlage und Artikel eine Position, Menge im Schema gezählt, Preis aus dem Artikelstamm" onClick={() => void change(() => proj.offerFromModel(view.id))}>
                Aus dem Modell
              </Btn>
            </>
          )}
          {view && view.status === "accepted" && !view.order && (
            <Btn primary disabled={busy} title="Nummer, Kunde, Anlagen und Total der Offerte; die Anlagen gelten als beauftragt" onClick={() => void change(() => proj.orderFromOffer(view.id))}>
              Auftrag erstellen
            </Btn>
          )}
          {view && view.order && view.diffs.length > 0 && (
            <Btn disabled={busy} title="Was sich im Schema seit dem Versand geändert hat, als Nachtrag zum Auftrag" onClick={() => void change(() => proj.changeOrderFromOffer(view.id))}>
              Nachtrag erstellen
            </Btn>
          )}
          {order && (
            <Btn danger disabled={busy} onClick={() => window.confirm(`Auftrag ${order.number} entfernen?`) && void change(() => proj.orderRemove(order.id), null)}>
              Auftrag entfernen
            </Btn>
          )}
          {view && view.status === "sent" && (
            <>
              <Btn disabled={busy} onClick={() => void change(() => proj.offerDecide(view.id, true))}>
                Angenommen
              </Btn>
              <Btn disabled={busy} onClick={() => void change(() => proj.offerDecide(view.id, false))}>
                Abgelehnt
              </Btn>
            </>
          )}
          {view && !edit && (
            <Btn disabled={busy} title="Ein Entwurf mit derselben Nummer, der wieder dem Modell folgt" onClick={() => void change(() => proj.offerNewVersion(view.id), null)}>
              Neue Version
            </Btn>
          )}
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
          {view && edit && (
            <>
              <Btn disabled={busy || !dirty || !!problem} onClick={() => draft && void change(() => proj.offerSet(view.id, draft))}>
                Speichern
              </Btn>
              <Btn primary disabled={busy || dirty || !view.positions.length} title="Mengen und Preise werden festgehalten" onClick={() => void change(() => proj.offerSend(view.id))}>
                Versenden
              </Btn>
            </>
          )}
        </>
      }
    >
      <div className="sg-book sg-offers">
        <div className="sg-book-list">
          <div className="sg-book-search">
            <select className="sg-input" value={customer} aria-label="Kunde der neuen Offerte" title="Kunde der neuen Offerte" disabled={!data?.parties.length} onChange={(e) => setCustomer(e.target.value)}>
              {!data?.parties.length && <option value="">(keine Beteiligten)</option>}
              {data?.parties.map(([id, l]) => (
                <option key={id} value={id}>
                  {l}
                </option>
              ))}
            </select>
            <button type="button" className="sg-btn sg-btn--icon" aria-label="Neue Offerte" title="Neue Offerte" disabled={busy || !customer} onClick={() => void change(() => proj.offerNew(customer), null)}>
              <Plus size={14} />
            </button>
          </div>
          <div className="sg-book-rows" role="listbox" aria-label="Offerten">
            {data?.offers.map((o) => (
              <div key={o.id} role="option" aria-selected={cur === o.id} className={`sg-book-row${cur === o.id ? " is-on" : ""}`} title={o.customer} onClick={() => pick(o.id)}>
                <span>{o.name}</span>
                <span className="sg-muted">{o.status_label}</span>
              </div>
            ))}
            {data && !data.has_project && <Note>Das Schema gehört zu keinem Projekt.</Note>}
            {data?.has_project && !data.offers.length && <Note>{data.parties.length ? "Noch keine: Kunde wählen und +." : "Erst den Kunden im Projekt-Popover aus dem Adressbuch aufnehmen."}</Note>}
            {!!data?.orders.length && <Section>Aufträge</Section>}
            {data?.orders.map((o) => (
              <div key={o.id} role="option" aria-selected={cur === o.id} className={`sg-book-row${cur === o.id ? " is-on" : ""}${o.parent ? " is-child" : ""}`} title={`${o.kind_label}, ${o.customer}`} onClick={() => pick(o.id)}>
                <span>{o.number}</span>
                <span className="sg-muted">{o.status_label}</span>
              </div>
            ))}
          </div>
          {data?.has_project && (
            <div className="sg-offer-erp">
              <Btn disabled={busy} title="Kunden mit Kundennummer aus dem ERP-Ordner der Firma (erp/kunden.xlsx oder .csv) ins Adressbuch" onClick={() => void erp(() => proj.erpReadCustomers())}>
                Kunden aus ERP
              </Btn>
              <Btn disabled={busy || !data.orders.length} title="Die Aufträge des Projekts in erp/auftraege.xlsx im Firmenordner" onClick={() => void erp(() => proj.erpWriteOrders())}>
                Aufträge ans ERP
              </Btn>
            </div>
          )}
        </div>
        <div className="sg-offer">
          {order ? (
            <>
              <Section>
                {order.kind_label} {order.number}
              </Section>
              <div className="sg-offer-facts">
                <span>Kunde</span>
                <span>{order.customer}</span>
                {order.parent && (
                  <>
                    <span>Zu Auftrag</span>
                    <span>{order.parent}</span>
                  </>
                )}
                <span>Offerte</span>
                <span>{order.offer || "–"}</span>
                <span>Anlagen</span>
                <span>{order.plants || "–"}</span>
                <span>Betrag</span>
                <span>{order.amount === null ? "–" : `CHF ${money(order.amount)}`}</span>
                <span>Datum</span>
                <span>{order.date || "–"}</span>
              </div>
              <label className="sg-bld-row">
                <span>Status</span>
                <select className="sg-input" value={order.status} aria-label="Status" disabled={busy} onChange={(e) => void change(() => proj.orderStatus(order.id, e.target.value as OrderStatus))}>
                  {data?.order_statuses.map(([k, l]) => (
                    <option key={k} value={k}>
                      {l}
                    </option>
                  ))}
                </select>
              </label>
            </>
          ) : !view || !draft ? (
            <Note>{data ? "Keine Offerte gewählt." : "Offerten werden geladen …"}</Note>
          ) : (
            <>
              <div className="sg-offer-head">
                <div>
                  {text("Nummer", draft.number, (v) => setHead({ number: v }), { mono: true })}
                  <label className="sg-bld-row">
                    <span>Kunde</span>
                    <select className="sg-input" value={draft.customer ?? ""} aria-label="Kunde" disabled={!edit} onChange={(e) => setHead({ customer: e.target.value || null })}>
                      {data?.parties.map(([id, l]) => (
                        <option key={id} value={id}>
                          {l}
                        </option>
                      ))}
                    </select>
                  </label>
                  <NumberField edit={edit} label="Rabatt %" value={draft.discount} show={percent} parse={parsePercent} on={(v) => setHead({ discount: v })} />
                </div>
                <div>
                  {text("Datum", draft.date, (v) => setHead({ date: v }), { placeholder: "TT.MM.JJJJ" })}
                  {text("Gültig bis", draft.valid_until, (v) => setHead({ valid_until: v }), { placeholder: "TT.MM.JJJJ" })}
                  <NumberField edit={edit} label="MWST %" value={draft.vat} show={percent} parse={parsePercent} on={(v) => setHead({ vat: v })} />
                </div>
              </div>
              <div className="sg-offer-status sg-muted">
                V{view.version}: {view.status_label}
                {edit ? ", Mengen und Preise folgen dem Modell bis zum Versand" : ", Mengen und Preise festgehalten"}
              </div>
              <div className="sg-offer-table" role="grid" aria-label="Positionen">
                <div className="sg-offer-tr sg-offer-th">
                  <span>Nr.</span>
                  <span>Text</span>
                  <span>Einheit</span>
                  <span className="is-num">Menge</span>
                  <span className="is-num">Preis</span>
                  <span className="is-num">Betrag</span>
                  <span className="is-num">{edit ? "" : "Jetzt"}</span>
                </div>
                {view.positions.map((p, i) => {
                  const d = diffAt(i);
                  return (
                    <div key={i} role="row" aria-selected={sel === i} className={`sg-offer-tr${sel === i ? " is-on" : ""}${d ? " is-changed" : ""}`} onClick={() => setSel(i)} title={p.counted ? countLabel(p, counted, plants) : undefined}>
                      <span className="sg-mono">{p.number}</span>
                      <span>{p.text}</span>
                      <span>{p.unit}</span>
                      <span className="is-num">
                        {p.quantity_used}
                        {p.counted && edit ? " ↻" : ""}
                      </span>
                      <span className="is-num">{p.price_used === null ? "–" : money(p.price_used)}</span>
                      <span className="is-num">{money(p.amount)}</span>
                      <span className="is-num">{d ? `${d.quantity_now}${d.price_now !== null && d.price_now !== d.stated_price ? ` à ${money(d.price_now)}` : ""} (${d.delta > 0 ? "+" : ""}${money(d.delta)})` : ""}</span>
                    </div>
                  );
                })}
                {!view.positions.length && <Note>Keine Positionen: «Aus dem Modell» oder + Position.</Note>}
              </div>
              <div className="sg-offer-sums">
                <span>Netto {money(view.totals.net)}</span>
                {view.totals.discount !== 0 && <span>Rabatt −{money(view.totals.discount)}</span>}
                <span>MWST {money(view.totals.vat)}</span>
                <strong>Total CHF {money(view.totals.gross)}</strong>
              </div>
              {view.diffs.length > 0 && (
                <Note>
                  Das Schema weicht in {view.diffs.length} Positionen ab: {view.diff_total > 0 ? "+" : ""}
                  {money(view.diff_total)} CHF inkl. MWST, Grundlage für einen Nachtrag.
                </Note>
              )}
              {view.notes.map((n) => (
                <Note key={n}>{n}</Note>
              ))}
              {edit && (
                <div className="sg-bld-acts">
                  <Btn
                    onClick={() => {
                      setDraft({ ...draft, positions: [...draft.positions, emptyPosition()] });
                      setSel(draft.positions.length);
                    }}
                  >
                    + Position
                  </Btn>
                  {pos && (
                    <button type="button" className="sg-btn sg-btn--icon" aria-label="Position entfernen" title="Position entfernen" onClick={() => setDraft({ ...draft, positions: draft.positions.filter((_, i) => i !== sel) })}>
                      <Trash size={13} />
                    </button>
                  )}
                </div>
              )}
              {pos && edit && (
                <>
                  <Section>Position {sel + 1}</Section>
                  <div className="sg-offer-head">
                    <div>
                      {text("Nr. (NPK)", pos.number, (v) => setPos({ number: v }), { mono: true })}
                      {text("Text", pos.text, (v) => setPos({ text: v }))}
                      {text("Einheit", pos.unit, (v) => setPos({ unit: v }))}
                      <label className="sg-bld-row">
                        <span>Anlage</span>
                        <select className="sg-input" value={pos.plant ?? ""} aria-label="Anlage" onChange={(e) => setPos({ plant: e.target.value || null })}>
                          <option value="">–</option>
                          {plants.map(([id, l]) => (
                            <option key={id} value={id}>
                              {l}
                            </option>
                          ))}
                        </select>
                      </label>
                    </div>
                    <div>
                      <label className="sg-bld-row">
                        <span>Menge</span>
                        <select className="sg-input" value={pos.counted ? "counted" : "manual"} aria-label="Menge" onChange={(e) => setPos({ counted: e.target.value === "counted" })}>
                          <option value="manual">von Hand</option>
                          <option value="counted">im Schema gezählt</option>
                        </select>
                      </label>
                      {pos.counted ? (
                        <>
                          <label className="sg-bld-row">
                            <span>Zählt</span>
                            <select className="sg-input" value={pos.what} aria-label="Zählt" onChange={(e) => setPos({ what: e.target.value as Counted })}>
                              {counted.map(([k, l]) => (
                                <option key={k} value={k}>
                                  {l}
                                </option>
                              ))}
                            </select>
                          </label>
                          <label className="sg-bld-row">
                            <span>Nur Anlage</span>
                            <select className="sg-input" value={pos.count_plant ?? ""} aria-label="Nur Anlage" onChange={(e) => setPos({ count_plant: e.target.value || null })}>
                              <option value="">alle</option>
                              {plants.map(([id, l]) => (
                                <option key={id} value={id}>
                                  {l}
                                </option>
                              ))}
                            </select>
                          </label>
                          {text("Nur Artikel", pos.count_article, (v) => setPos({ count_article: v }), { mono: true, placeholder: "alle" })}
                        </>
                      ) : (
                        <NumberField edit={edit} label="Anzahl" value={pos.quantity} show={String} parse={parseQuantity} on={(v) => setPos({ quantity: v })} />
                      )}
                      <label className="sg-bld-row">
                        <span>Preis</span>
                        <select className="sg-input" value={pos.from_article ? "article" : "manual"} aria-label="Preis" onChange={(e) => setPos({ from_article: e.target.value === "article" })}>
                          <option value="manual">von Hand</option>
                          <option value="article">aus dem Artikelstamm</option>
                        </select>
                      </label>
                      {pos.from_article ? text("Artikel", pos.article, (v) => setPos({ article: v }), { mono: true }) : <NumberField edit={edit} label="Preis CHF" value={pos.price} show={money} parse={parseMoney} on={(v) => setPos({ price: v })} />}
                    </div>
                  </div>
                </>
              )}
            </>
          )}
        </div>
      </div>
    </Win>
  );
}
