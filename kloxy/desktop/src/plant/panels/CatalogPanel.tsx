import { activateRow } from "../../shell/access";
import { useCallback, useEffect, useMemo, useState } from "react";
import { execKernel } from "../../commands/registry";
import { plant, type CatalogOverview } from "../ipc_plant";
import { STATUS, datapointLine, filterProducts, filterTypes, paramLine, productTypeLabel } from "../ioLogic";
import { openPanel } from "../../shell/panels/index";
import { msg } from "./ioCommands";
import { Status, Win } from "./IoWin";
import { setAggregatePreset } from "./presets";

export function CatalogPanel() {
  const [cat, setCat] = useState<CatalogOverview | null>(null);
  const [q, setQ] = useState("");
  const [tab, setTab] = useState<"typen" | "produkte">("typen");
  const [open, setOpen] = useState("");
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const load = useCallback(() => void plant.catalog().then(setCat).catch((e) => setError(msg(e))), []);
  useEffect(load, [load]);
  const start = async () => {
    const r = await execKernel("pr.catalog", "aktion=startkatalog");
    setError(r.ok ? "" : r.message);
    setMessage(r.ok ? r.message : "");
    load();
  };
  const types = useMemo(() => filterTypes(cat?.types ?? [], q), [cat, q]);
  const products = useMemo(() => filterProducts(cat?.products ?? [], q), [cat, q]);
  const empty = !!cat && cat.types.length === 0 && cat.products.length === 0;
  return (
    <Win
      title="Katalog"
      width={820}
      footer={
        <>
          <span className="sg-muted sg-mono" style={{ marginRight: "auto", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", minWidth: 0, flex: 1 }} title={cat?.dir}>{cat?.dir}</span>
          <button type="button" className="sg-btn sg-btn--secondary" onClick={load}>Aktualisieren</button>
        </>
      }
    >
      <div style={{ display: "flex", gap: 12, alignItems: "center", padding: "8px var(--form-pad)", position: "sticky", top: 0, background: "var(--surface-raised)", zIndex: 1, borderBottom: "1px solid var(--line)" }}>
        <input className="sg-input" style={{ flex: 1 }} autoFocus value={q} placeholder="Suchen: Wörter in beliebiger Reihenfolge" id="catalog-search" aria-label="Suche im Katalog" onChange={(e) => setQ(e.target.value)} />
        <div className="sg-seg" role="tablist">
          <button type="button" role="tab" aria-selected={tab === "typen"} className={`sg-btn ${tab === "typen" ? "sg-btn--primary" : "sg-btn--secondary"}`} onClick={() => setTab("typen")}>Aggregattypen {types.length}</button>
          <button type="button" role="tab" aria-selected={tab === "produkte"} className={`sg-btn ${tab === "produkte" ? "sg-btn--primary" : "sg-btn--secondary"}`} onClick={() => setTab("produkte")}>Produkte {products.length}</button>
        </div>
      </div>
      {cat?.offline && <div className="sg-muted" style={{ padding: "6px var(--form-pad)" }}>Der Katalogordner ist nicht erreichbar: lokale Kopie vom {cat.offline}, nur lesbar.</div>}
      {cat && cat.problems.length > 0 && <div className="sg-muted" style={{ padding: "6px var(--form-pad)" }}>{cat.problems.length} Datei(en) nicht lesbar: {cat.problems.slice(0, 3).join("; ")}</div>}
      {empty && (
        <div style={{ padding: "16px" }}>
          <div className="sg-muted" style={{ marginBottom: 8 }}>{cat?.exists ? "Der Katalog ist leer." : "Es gibt noch keinen Katalog."} Der Startkatalog legt die 18 Aggregattypen als Entwurf an.</div>
          <button type="button" className="sg-btn sg-btn--primary" onClick={() => void start()}>Startkatalog anlegen</button>
        </div>
      )}
      {!empty && tab === "typen" && (
        <table className="sg-table">
          <thead>
            <tr><th style={{ width: 56 }}>Code</th><th>Name</th><th style={{ width: 110 }}>Gewerke</th><th style={{ width: 100 }}>Status</th><th style={{ width: 52 }}>Stand</th></tr>
          </thead>
          <tbody>
            {types.flatMap((t) => {
              const rows = [
                <tr key={t.id} tabIndex={0} onKeyDown={activateRow} aria-expanded={open === t.id} style={{ cursor: "pointer" }} onClick={() => setOpen(open === t.id ? "" : t.id)}>
                  <td className="mono">{t.code}</td><td>{t.name}</td><td className="sg-muted">{t.trades.join(", ")}</td><td className="sg-muted">{STATUS[t.status]}</td><td className="mono sg-muted">{t.version}</td>
                </tr>,
              ];
              if (open === t.id)
                rows.push(
                  <tr key={t.id + "d"}>
                    <td colSpan={5} style={{ height: "auto", padding: "8px var(--form-pad)", whiteSpace: "normal" }}>
                      {t.note && <div style={{ marginBottom: 6 }}>{t.note}</div>}
                      {t.params.length > 0 && (
                        <div style={{ marginBottom: 6 }}>
                          <b>Parameter</b>
                          {t.params.map((p) => (
                            <div key={p.key} className="sg-muted">{paramLine(p)}</div>
                          ))}
                        </div>
                      )}
                      {t.datapoints.length > 0 && (
                        <div style={{ marginBottom: 6 }}>
                          <b>Soll-Datenpunkte</b>
                          {t.datapoints.map((d, i) => (
                            <div key={i} className="sg-muted"><span className="sg-mono">{d.function} {d.channel}</span>, {datapointLine(d)}</div>
                          ))}
                        </div>
                      )}
                      <button type="button" className="sg-btn sg-btn--secondary" disabled={t.status === "deprecated"} title={t.status === "deprecated" ? "Abgekündigte Typen sind für neue Aggregate gesperrt" : undefined} onClick={() => { setAggregatePreset(t.code); openPanel("pr.aggregate"); }}>Als Aggregat anlegen</button>
                    </td>
                  </tr>,
                );
              return rows;
            })}
          </tbody>
        </table>
      )}
      {!empty && tab === "produkte" && (
        <table className="sg-table">
          <thead>
            <tr><th style={{ width: 150 }}>Hersteller</th><th>Typ</th><th style={{ width: 130 }}>Artikel</th><th style={{ width: 150 }}>Aggregattyp</th><th style={{ width: 100 }}>Status</th></tr>
          </thead>
          <tbody>
            {products.map((p) => (
              <tr key={p.id}>
                <td>{p.maker}</td><td>{p.typ}</td><td className="mono sg-muted">{p.article_no}</td>
                <td className="sg-muted">{productTypeLabel(p, cat?.types ?? [])}</td>
                <td className="sg-muted">{STATUS[p.status]}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {!empty && cat && ((tab === "typen" && types.length === 0) || (tab === "produkte" && products.length === 0)) && <div className="sg-muted" style={{ padding: "12px var(--form-pad)" }}>Keine Treffer.</div>}
      <Status message={message} error={error} />
    </Win>
  );
}
