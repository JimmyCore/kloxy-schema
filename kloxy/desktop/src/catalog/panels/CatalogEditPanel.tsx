// The window "Katalog pflegen": search, product and type tables, and the way into the product form and the import.

import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { Btn, Note, useAction, Win } from "../../project/projectUi";
import { Check, Seg, Toolbar, cell } from "../../shell/form";
import { closePanel } from "../../shell/panels/index";
import { cat, emptyProduct, productInput, STATUS_LABEL, type CatList, type CatType, type ProductInput, type Status } from "../ipc";
import { emptyCatalogText, exportMessage, firstTypeId, listError, money, noProductsText } from "../catalogLogic";
import { ImportWizard } from "./ImportWizard";
import { EngineeringCatalog } from "./EngineeringCatalog";
import { ProductForm } from "./ProductForm";
import { STATUSES, WIN_H, WIN_W } from "./shared";

type Mode = "engineering" | "list" | "edit" | "import";

export function CatalogEditPanel() {
  const [mode, setMode] = useState<Mode>("list");
  const [data, setData] = useState<CatList | null>(null);
  const [q, setQ] = useState("");
  const [typeId, setTypeId] = useState("");
  const [old, setOld] = useState(false);
  const [tab, setTab] = useState<"produkte" | "typen">("produkte");
  const [edit, setEdit] = useState<ProductInput | null>(null);
  const [note, setNote] = useState("");
  const { err, setErr, run } = useAction();

  const load = () => cat.list(q, typeId || null, old).then(setData).catch((e) => setErr(String(e)));
  useEffect(() => {
    const t = setTimeout(() => void load(), 120);
    return () => clearTimeout(t);
  }, [q, typeId, old]);

  const back = (message = "") => {
    setMode("list");
    setEdit(null);
    setNote(message);
    void load();
  };
  const firstType = firstTypeId(data?.types);
  const newProduct = () => {
    setErr("");
    setEdit(emptyProduct(typeId || firstType));
    setMode("edit");
  };
  const exportCsv = () =>
    run(async () => {
      const f = await save({ title: "Katalog als CSV speichern", defaultPath: "Katalog.csv", filters: [{ name: "CSV (Excel)", extensions: ["csv"] }] });
      if (!f) return;
      const n = await cat.export(f, q, typeId || null, old);
      setNote(exportMessage(n, f));
    });
  const setTypeStatus = (t: CatType, status: Status) =>
    run(async () => {
      await cat.status("typ", t.id, status);
      setNote(`${t.code} ${t.name}: ${STATUS_LABEL[status]}.`);
      await load();
    });

  if (mode === "edit" && edit) return <ProductForm data={data} initial={edit} onBack={back} />;
  if (mode === "engineering") return <EngineeringCatalog back={back} />;
  if (mode === "import") return <ImportWizard onBack={back} />;

  const products = data?.products ?? [];
  return (
    <Win
      title="Katalog pflegen"
      width={WIN_W}
      height={WIN_H}
      hint={note || undefined}
      error={err || listError(data)}
      onClose={closePanel}
      footer={
        <>
          <span className="sg-muted sg-mono" style={{ marginRight: "auto", ...cell, minWidth: 0, flex: 1 }} title={data?.dir}>{data?.dir}</span>
          <Btn onClick={() => setMode("engineering")}>Anlagen und Profile</Btn>
          <Btn onClick={() => void exportCsv()} disabled={tab !== "produkte" || products.length === 0} title="Die angezeigten Produkte als CSV für Excel speichern">Exportieren …</Btn>
          <Btn onClick={() => { setErr(""); setMode("import"); }} title="Produktliste (Excel, CSV) oder Herstellerdaten (BMEcat) einlesen">Einlesen …</Btn>
          <Btn primary onClick={newProduct} disabled={!data || data.types.length === 0} title={data && data.types.length === 0 ? "Zuerst den Startkatalog anlegen (Fenster Katalog)" : undefined}>Neues Produkt</Btn>
          <Btn onClick={closePanel}>Schliessen</Btn>
        </>
      }
    >
      <Toolbar>
        <input className="sg-input" style={{ flex: 1 }} autoFocus value={q} placeholder="Suchen: Wörter in beliebiger Reihenfolge" aria-label="Suche im Katalog" onChange={(e) => setQ(e.target.value)} />
        <select className="sg-input" style={{ width: 200, flex: "none" }} value={typeId} aria-label="Aggregattyp" onChange={(e) => setTypeId(e.target.value)}>
          <option value="">Alle Aggregattypen</option>
          {(data?.types ?? []).map((t) => <option key={t.id} value={t.id}>{t.code} {t.name}</option>)}
        </select>
        <Check label="Abgekündigte" value={old} onChange={setOld} />
        <Seg value={tab} onChange={setTab} items={[["produkte", `Produkte ${products.length}`], ["typen", `Typen ${data?.types.length ?? 0}`]]} />
      </Toolbar>
      {data && data.types.length === 0 && data.total_products === 0 && (
        <Note>{emptyCatalogText(data.exists)}</Note>
      )}
      {tab === "produkte" ? (
        <table className="sg-table" style={{ tableLayout: "fixed" }}>
          <colgroup><col style={{ width: 140 }} /><col style={{ width: 190 }} /><col style={{ width: 150 }} /><col style={{ width: 120 }} /><col style={{ width: 90 }} /><col style={{ width: 100 }} /><col style={{ width: 50 }} /></colgroup>
          <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Hersteller</th><th>Typ</th><th>Aggregat</th><th>Artikel-Nr.</th><th style={{ textAlign: "right" }}>Preis</th><th>Status</th><th>Stand</th></tr></thead>
          <tbody>
            {products.map((p) => (
              <tr key={p.id} style={{ cursor: "pointer" }} onClick={() => { setErr(""); setEdit(productInput(p)); setMode("edit"); }}>
                <td style={{ paddingLeft: "var(--form-pad)", ...cell }}>{p.maker}</td>
                <td style={cell}>{p.typ}</td>
                <td className="sg-muted" style={cell}>{p.type_label}</td>
                <td className="mono sg-muted" style={cell}>{p.article_no}</td>
                <td className="mono" style={{ textAlign: "right" }}>{money(p.price)}</td>
                <td className="sg-muted">{STATUS_LABEL[p.status]}</td>
                <td className="mono sg-muted">{p.version}</td>
              </tr>
            ))}
            {data && products.length === 0 && <tr><td colSpan={7} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>{noProductsText(data.total_products)}</td></tr>}
          </tbody>
        </table>
      ) : (
        <table className="sg-table" style={{ tableLayout: "fixed" }}>
          <colgroup><col style={{ width: 60 }} /><col /><col style={{ width: 90 }} /><col style={{ width: 150 }} /><col style={{ width: 50 }} /></colgroup>
          <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Code</th><th>Name</th><th style={{ textAlign: "right" }}>Produkte</th><th>Status</th><th>Stand</th></tr></thead>
          <tbody>
            {(data?.types ?? []).map((t) => (
              <tr key={t.id}>
                <td className="mono" style={{ paddingLeft: "var(--form-pad)" }}>{t.code}</td>
                <td style={cell} title={t.id}>{t.name}</td>
                <td className="mono sg-muted" style={{ textAlign: "right" }}>{t.products}</td>
                <td><select className="sg-input" value={t.status} aria-label={`Status ${t.code} ${t.name}`} onChange={(e) => void setTypeStatus(t, e.target.value as Status)}>{STATUSES.map((s) => <option key={s} value={s}>{STATUS_LABEL[s]}</option>)}</select></td>
                <td className="mono sg-muted">{t.version}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Win>
  );
}
