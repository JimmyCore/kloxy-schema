import { useEffect, useRef, useState } from "react";
import { useUi } from "../../state";
import { plant, type AggregateChoice, type AggregateDefaults, type CatalogOverview, type Product } from "../ipc_plant";
import { aggregateArg, aggregateBlocked, columnBad, defaultParams, initialPage, numberBad, paramLabel, pickCode, productsOf, refPage } from "../ioLogic";
import { Modal, Row } from "../../project/PageDialogs";
import { closePanel } from "../../shell/panels/index";
import { msg, run } from "./ioCommands";
import { takeAggregatePreset } from "./presets";

export function AggregatePanel() {
  const pages = useUi((s) => s.pages);
  const cur = useUi((s) => s.page);
  const prPages = pages.filter((p) => p.kind === "prinzip");
  const [choices, setChoices] = useState<AggregateChoice[]>([]);
  const [fromCat, setFromCat] = useState(false);
  const [products, setProducts] = useState<Product[]>([]);
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const nameSet = useRef(false);
  const [page, setPage] = useState(() => initialPage(prPages, cur));
  const [column, setColumn] = useState("1");
  const [anl, setAnl] = useState("");
  const [num, setNum] = useState("");
  const [numSet, setNumSet] = useState(false);
  const [params, setParams] = useState<Record<string, string>>({});
  const [product, setProduct] = useState("");
  const [def, setDef] = useState<AggregateDefaults | null>(null);
  const [err, setErr] = useState("");
  useEffect(() => {
    const pre = takeAggregatePreset();
    void plant.choices().then((c) => {
      setChoices(c.choices);
      setFromCat(c.from_catalog);
      setCode(pickCode(c.choices, pre));
    }).catch((e) => setErr(msg(e)));
    void plant.catalog().then((c: CatalogOverview) => setProducts(c.products)).catch(() => undefined);
  }, []);
  const choice = choices.find((c) => c.code === code);
  const ref = refPage(page, pages, cur);
  // proposal: plant and next free number depend on the sheet and the type
  useEffect(() => {
    if (!choice) return;
    let alive = true;
    void plant.defaults(ref, choice.code, choice.name).then((d) => {
      if (!alive) return;
      setDef(d);
      if (d) {
        setAnl(d.anl);
        if (!numSet) setNum(d.num);
      }
    }).catch((e) => alive && setErr(msg(e)));
    return () => {
      alive = false;
    };
  }, [choice, ref, numSet]);
  useEffect(() => {
    if (!choice) return;
    if (!nameSet.current) setName(choice.name);
    setParams(defaultParams(choice));
    setProduct("");
  }, [choice]);
  const mine = productsOf(products, choice);
  const colIsBad = columnBad(page, column, def ? def.columns : null);
  const numIsBad = numberBad(num);
  const go = async () => {
    if (!choice) return;
    const r = await run("pr.aggregate", aggregateArg({ choice, name, page, column, anl, num, numSet, params, product }));
    if (!r.ok) return setErr(r.message);
    closePanel();
  };
  return (
    <Modal
      title="Aggregat anlegen"
      hint={fromCat ? "Typ und Parameter kommen aus dem Katalog. Mit Blatt steht der Spaltentitel auf dem Prinzip-Blatt; ohne Blatt ändert sich nur das Anlagenmodell." : "Kein Katalog gefunden: es gilt die eingebaute Typliste (ohne Parameter und Produkte). Der Katalog legt Parameter, Datenpunkte und Produkte fest."}
      action={() => void go()}
      actionLabel="Anlegen"
      disabled={aggregateBlocked({ hasChoice: !!choice, def, colBad: colIsBad, numBad: numIsBad, page, anl })}
      error={err}
      onClose={closePanel}
    >
      <Row label="Typ">
        <select className="sg-input" value={code} onChange={(e) => { setCode(e.target.value); setNumSet(false); }} aria-label="Typ">
          {choices.map((c) => (
            <option key={`${c.code}${c.type_id ?? ""}`} value={c.code}>{c.code}, {c.name}</option>
          ))}
        </select>
      </Row>
      <Row label="Name"><input className="sg-input" autoFocus value={name} onChange={(e) => { setName(e.target.value); nameSet.current = true; }} aria-label="Name" /></Row>
      <Row label="Blatt">
        <select className="sg-input" value={page} onChange={(e) => { setPage(e.target.value); setNumSet(false); }} aria-label="Blatt">
          <option value="">Nur im Modell</option>
          {prPages.map((p) => (
            <option key={p.num} value={p.num}>{p.num}  {p.title}</option>
          ))}
        </select>
      </Row>
      {page && <Row label={`Spalte (1–${def?.columns ?? "?"})`}><input className="sg-input sg-mono" value={column} onChange={(e) => setColumn(e.target.value)} aria-label="Spalte" /></Row>}
      <Row label="Anlage"><input className="sg-input sg-mono" value={anl} disabled={!!page} title={page ? "Die Anlage ist die des Blatts" : undefined} onChange={(e) => setAnl(e.target.value)} aria-label="Anlage" /></Row>
      <Row label="Nummer"><input className="sg-input sg-mono" value={num} placeholder="nächste freie" onChange={(e) => { setNum(e.target.value); setNumSet(true); }} aria-label="Nummer" /></Row>
      {choice?.params.map((p) => (
        <Row key={p.key} label={paramLabel(p)}>
          {p.choices && p.choices.length > 0 ? (
            <select className="sg-input" value={params[p.key] ?? ""} onChange={(e) => setParams({ ...params, [p.key]: e.target.value })} aria-label={p.label}>
              {!p.default && <option value="">–</option>}
              {p.choices.map((c) => (
                <option key={c} value={c}>{c}</option>
              ))}
            </select>
          ) : (
            <input className="sg-input" value={params[p.key] ?? ""} onChange={(e) => setParams({ ...params, [p.key]: e.target.value })} aria-label={p.label} />
          )}
        </Row>
      ))}
      {mine.length > 0 && (
        <Row label="Produkt">
          <select className="sg-input" value={product} onChange={(e) => setProduct(e.target.value)} aria-label="Produkt">
            <option value="">Keines</option>
            {mine.map((p) => (
              <option key={p.id} value={p.id}>{p.maker} {p.typ}</option>
            ))}
          </select>
        </Row>
      )}
    </Modal>
  );
}
