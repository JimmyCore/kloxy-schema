// Neues Blatt aus Formular, Firmenvorlage oder SPS-Karte, und „Als Blattvorlage speichern“ in den Firmenordner `Vorlagen`.
// Vorlagen liegen in Ordnern (z.B. SPS/Saia, Leistung, Feldgeräte); eine Vorlage bringt ihre Geräte mit.

import { useEffect, useMemo, useState } from "react";
import { applyPages } from "../commands/open";
import { execKernel } from "../commands/registry";
import { core, type FormInfo } from "../ipc";
import { argVal, plc, type PlcOverview } from "../plc/ipc";
import { desktopClient } from "../desktopClient";
import { store, useUi } from "../state";
import { close, Modal, Row } from "./PageDialogs";
import { Seg } from "../settings/controls";

const invoke = desktopClient<{
  "kxcore :: templates :: TemplateNode": TemplateNode;
}>();

export interface TemplateNode {
  name: string;
  rel: string;
  path: string;
  folder: boolean;
  children: TemplateNode[];
}

const templatesTree = () => invoke("templates_tree");
const num = (s: string) => (/^\d+$/.test(s.trim()) ? parseInt(s, 10) : NaN);

/** Baum flach mit Tiefe (für eine Liste mit Einrückung). */
function flat(nodes: TemplateNode[], depth = 0, out: { n: TemplateNode; depth: number }[] = []) {
  for (const n of nodes) {
    out.push({ n, depth });
    if (n.folder) flat(n.children, depth + 1, out);
  }
  return out;
}

type Source = "formular" | "vorlage" | "sps";

export function NewSheet() {
  const [forms, setForms] = useState<FormInfo[]>([]);
  const [n, setN] = useState("");
  const [title, setTitle] = useState("");
  const [form, setForm] = useState("");
  const [src, setSrc] = useState<Source>("formular");
  const [tree, setTree] = useState<TemplateNode[]>([]);
  const [tpl, setTpl] = useState("");
  const [ov, setOv] = useState<PlcOverview | null>(null);
  const [station, setStation] = useState<number | null>(null);
  const [slot, setSlot] = useState<number | null>(null);
  const [err, setErr] = useState("");
  useEffect(() => {
    void core.pageDefaults().then(([f, next]) => {
      setForms(f);
      setForm(f[0]?.path ?? "");
      setN(String(next));
    });
    void templatesTree().then(setTree).catch(() => setTree([]));
    void plc.overview().then((o) => {
      setOv(o);
      const st = o.stations.find((s) => s.slots.some((x) => x.module && x.module.channels.length > 0));
      setStation(st?.id ?? null);
      setSlot(st?.slots.find((x) => x.module && x.module.channels.length > 0)?.slot ?? null);
    });
  }, []);
  const rows = useMemo(() => flat(tree), [tree]);
  const st = ov?.stations.find((s) => s.id === station);
  const cards = st?.slots.filter((x) => x.module && x.module.channels.length > 0) ?? [];
  const card = cards.find((x) => x.slot === slot);
  const whole = slot === -1;
  const ready = !isNaN(num(n)) && (src === "formular" ? !!form : src === "vorlage" ? !!tpl : (!!card || (whole && !!st)) && !!form);
  const go = async () => {
    try {
      const target = num(n);
      if (src === "formular") {
        const r = await core.pageNew(target, title, form);
        applyPages(r.info, target, r.message);
      } else if (src === "vorlage") {
        const name = rows.find((r) => r.n.path === tpl)?.n.name ?? "";
        const r = await core.pageFromTemplate(target, tpl, title.trim() || name);
        applyPages(r.info, target, r.message);
      } else if (st && (card || whole)) {
        const parts = [`station=${st.id}`, whole ? "art=station" : `steckplatz=${card?.slot}`, `blatt=${target}`, `formular=${argVal(form)}`];
        if (title.trim()) parts.push(`titel=${argVal(title)}`);
        const r = await execKernel("plc.sheet", parts.join(";"));
        if (!r.ok) return setErr(r.message);
        applyPages(await core.workspace(), target, r.message);
      }
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal title="Neues Blatt" action={() => void go()} actionLabel="Erstellen" disabled={!ready} error={err} onClose={close}>
      <Row label="Nummer"><input className="sg-input sg-mono" autoFocus value={n} onChange={(e) => setN(e.target.value)} aria-label="Nummer" /></Row>
      <Row label="Titel"><input className="sg-input" value={title} placeholder={src === "sps" && whole && st ? `SPS-Station ${st.tag} ${st.head.typ}` : src === "sps" && card ? `SPS-Karte ${card.module?.tag} ${card.module?.info.typ}` : ""} onChange={(e) => setTitle(e.target.value)} aria-label="Titel" /></Row>
      <Row label="Grundlage">
        <Seg<Source> label="Grundlage" value={src} onChange={(v) => (setSrc(v), setErr(""))} options={[{ value: "formular", label: "Leer" }, { value: "vorlage", label: "Blattvorlage" }, { value: "sps", label: "SPS-Karte" }]} />
      </Row>
      {src !== "vorlage" && (
        <Row label="Formular">
          <select className="sg-input" value={form} onChange={(e) => setForm(e.target.value)} aria-label="Formular">
            {forms.length === 0 && <option value="">Keine Formulare gefunden</option>}
            {forms.map((f) => (
              <option key={f.path} value={f.path}>{f.name}</option>
            ))}
          </select>
        </Row>
      )}
      {src === "vorlage" &&
        (rows.length === 0 ? (
          <div className="sg-muted" style={{ padding: "0 var(--form-pad)", lineHeight: "18px" }}>
            Noch keine Blattvorlagen. Ein Blatt in der Blattliste mit Rechtsklick „Als Blattvorlage speichern …“ ablegen; es erscheint dann hier, nach Ordnern geordnet.
          </div>
        ) : (
          <div role="listbox" aria-label="Blattvorlagen" style={{ maxHeight: 240, overflowY: "auto", margin: "0 16px", border: "1px solid var(--line)" }}>
            {rows.map(({ n: t, depth }) =>
              t.folder ? (
                <div key={t.rel} className="sg-group" style={{ paddingLeft: 8 + depth * 14 }}>
                  <span>{t.name}</span>
                </div>
              ) : (
                <div
                  key={t.rel}
                  role="option"
                  aria-selected={tpl === t.path}
                  className={`sg-row${tpl === t.path ? " is-selected is-focus" : ""}`}
                  style={{ paddingLeft: 8 + depth * 14 }}
                  onClick={() => setTpl(t.path)}
                  onDoubleClick={() => (setTpl(t.path), void go())}
                  title={t.path}
                >
                  <span className="label">{t.name}</span>
                </div>
              ),
            )}
          </div>
        ))}
      {src === "sps" &&
        (!ov || ov.stations.length === 0 ? (
          <div className="sg-muted" style={{ padding: "0 var(--form-pad)", lineHeight: "18px" }}>
            Lege unter «SPS / E/A» im Reiter «SPS» eine Station an und stecke Karten. Hier erhält jede Karte ein eigenes Blatt.
          </div>
        ) : (
          <>
            <Row label="Station">
              <select className="sg-input" value={station ?? ""} aria-label="Station" onChange={(e) => {
                const id = parseInt(e.target.value, 10);
                setStation(id);
                setSlot(ov.stations.find((s) => s.id === id)?.slots.find((x) => x.module && x.module.channels.length > 0)?.slot ?? null);
              }}>
                {ov.stations.map((s) => (
                  <option key={s.id} value={s.id}>{s.tag} {s.head.typ}</option>
                ))}
              </select>
            </Row>
            <Row label="Karte">
              <select className="sg-input" value={slot ?? ""} aria-label="Karte" onChange={(e) => setSlot(parseInt(e.target.value, 10))}>
                {!st?.rio && <option value={-1}>Hardware-Übersicht der Station (Station und alle Kartenübersichten)</option>}
                {cards.length === 0 && <option value="">Keine Karte mit Kanälen gesteckt</option>}
                {cards.map((x) => (
                  <option key={x.slot} value={x.slot}>
                    {st?.rio ? "" : `Steckplatz ${x.slot}: `}{x.module?.info.typ} ({x.module?.info.summary})
                  </option>
                ))}
              </select>
            </Row>
          </>
        ))}
    </Modal>
  );
}

/** „Als Blattvorlage speichern“: Ordner und Name im Firmenordner `Vorlagen`, ohne Dateidialog. */
export function SaveTemplate() {
  const page = useUi((s) => s.dialogPage);
  const pages = useUi((s) => s.pages);
  const [folders, setFolders] = useState<string[]>([]);
  const [folder, setFolder] = useState("");
  const [name, setName] = useState("");
  const [replace, setReplace] = useState(false);
  const [err, setErr] = useState("");
  useEffect(() => {
    const t = pages.find((p) => p.num === page)?.title ?? "";
    setName(t || `Blatt ${page}`);
    void templatesTree().then((tr) => setFolders(flat(tr).filter((r) => r.n.folder).map((r) => r.n.rel)));
  }, [page, pages]);
  const go = async () => {
    const parts = [`blatt=${page}`, `ordner=${argVal(folder)}`, `name=${argVal(name)}`];
    if (replace) parts.push("ersetzen=ja");
    const r = await execKernel("tpl.save", parts.join(";"));
    if (!r.ok) return setErr(r.message);
    store.set({ message: r.message });
    close();
  };
  return (
    <Modal title={`Blatt ${page} als Blattvorlage speichern`} hint="Firmenordner «Vorlagen», wählbar bei «Neues Blatt»." action={() => void go()} actionLabel="Speichern" disabled={!name.trim()} error={err} onClose={close}>
      <Row label="Ordner">
        <>
          <input className="sg-input" list="tpl-folders" value={folder} placeholder="z.B. SPS/Saia oder Leistung" onChange={(e) => setFolder(e.target.value)} aria-label="Ordner" />
          <datalist id="tpl-folders">
            {folders.map((f) => (
              <option key={f} value={f} />
            ))}
          </datalist>
        </>
      </Row>
      <Row label="Name"><input className="sg-input" value={name} onChange={(e) => setName(e.target.value)} aria-label="Name" /></Row>
      <Row label="">
        <label className="sg-cb">
          <input type="checkbox" checked={replace} onChange={(e) => setReplace(e.target.checked)} /> bestehende Vorlage ersetzen
        </label>
      </Row>
    </Modal>
  );
}
