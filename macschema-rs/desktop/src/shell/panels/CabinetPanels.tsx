// Fenster „Schaltschrank“ (cab.view), „Auswertungen“ (eval.lists) und „Makros“ (insert.macro.save). Die Fachlogik liegt im
// Kern (`mscore::cabinet`, `mscore::evaluations`, `mscore::macros`); hier stehen nur Eingaben und Anzeige. Das Ziehen von
// Geräten mit der Maus auf dem Blatt steht in `sheet/cabinetDrag.ts`; dieses Fenster ist der Weg über Listen und Zahlen.

import { Archive, ListMagnifyingGlass, Stack as StackIcon } from "@phosphor-icons/react";
import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useState } from "react";
import { execKernel } from "../../commands/registry";
import { cab, evals, macros, type CabinetOverview, type CabRailInfo, type CabViewInfo, type HousingInfo, type ListData, type MacroInfo, type MovePlan, type PartsOverview } from "../../ipc_cabinet";
import { useUi, view } from "../../state";
import { Row } from "../PageDialogs";
import { ICONS } from "../icons";
import { showTab } from "../../dock/actions";
import { closePanel, openPanel } from "./index";
import { afterChange, Btn, Note, Section, useAction, Win } from "./projectUi";

Object.assign(ICONS, { "cab.view": Archive, "eval.lists": ListMagnifyingGlass, "insert.macro.save": StackIcon });

const mm = (v: number) => `${Math.round(v)} mm`;
const money = (n: number | null) => (n === null ? "" : n.toLocaleString("de-CH", { minimumFractionDigits: 2, maximumFractionDigits: 2 }));
const cell = { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" } as const;
const base = (p: string) => p.split(/[\\/]/).pop() ?? p;

// ================================================================== Schaltschrank

/** Plätze zum Einsetzen auf einer Schiene, ohne das gewählte Gerät mitzuzählen. */
function slots(rail: CabRailInfo | undefined, sym: number | null) {
  const others = (rail?.groups ?? []).filter((g) => g.sym !== sym).length;
  return others + 1;
}

export function CabinetPanel() {
  const [ov, setOv] = useState<CabinetOverview | null>(null);
  const [housings, setHousings] = useState<HousingInfo[]>([]);
  const [ort, setOrt] = useState("");
  const [sel, setSel] = useState<number | null>(null);
  const [rail, setRail] = useState(0);
  const [place, setPlace] = useState(0);
  const [plan, setPlan] = useState<MovePlan | null>(null);
  const [newOrt, setNewOrt] = useState("");
  const [housing, setHousing] = useState("");
  const [newTitle, setNewTitle] = useState("");
  const [note, setNote] = useState("");
  const { err, busy, run } = useAction();

  useEffect(() => {
    void run(async () => {
      const [o, h] = await Promise.all([cab.overview(), cab.housings()]);
      setOv(o);
      setHousings(h);
      setHousing(h[0]?.id ?? "");
      setOrt(o.views[0]?.ort ?? "");
      setNewOrt(o.free_orts[0] ?? "");
    });
  }, []);

  const v: CabViewInfo | undefined = ov?.views.find((x) => x.ort === ort) ?? ov?.views[0];
  const here = useMemo(() => {
    if (!v || sel === null) return null;
    for (const r of v.rails) {
      const i = r.groups.findIndex((g) => g.sym === sel);
      if (i >= 0) return { rail: r.index, pos: i, tag: r.groups[i].tag };
    }
    return null;
  }, [v, sel]);

  const pick = (sym: number) => {
    setSel(sym);
    const r = v?.rails.find((x) => x.groups.some((g) => g.sym === sym));
    if (r) {
      setRail(r.index);
      setPlace(r.groups.findIndex((g) => g.sym === sym));
    }
  };

  // Vorschau: wie sähen die Schienen nach dem Verschieben aus (der Kern rechnet es durch und stellt es wieder her)
  useEffect(() => {
    if (!v || sel === null || !here) {
      setPlan(null);
      return;
    }
    let alive = true;
    void cab.planMove({ ort: v.ort, sym: sel, mode: "at", rail, index: place }).then((p) => alive && setPlan(p)).catch(() => alive && setPlan(null));
    return () => {
      alive = false;
    };
  }, [v?.ort, sel, rail, place, here?.rail, here?.pos, ov]);

  const apply = (r: Awaited<ReturnType<typeof cab.move>>) =>
    afterChange(r).then(() => {
      setOv(r.overview);
      setNote(r.message);
    });
  const move = (mode: "left" | "right" | "at") =>
    run(async () => {
      if (!v || sel === null) return;
      await apply(await cab.move({ ort: v.ort, sym: sel, mode, rail, index: place }));
    });
  const update = () =>
    run(async () => {
      await apply(await cab.update(v?.ort));
    });
  const create = () =>
    run(async () => {
      const r = await cab.add(newOrt.trim(), housing, undefined, newTitle.trim() || undefined);
      await afterChange(r);
      setOv(r.overview);
      setOrt(newOrt.trim().replace(/^\+/, ""));
      setNewOrt("");
      setNote(r.message);
      if (r.page) setTimeout(() => view.sheet?.scrollToPage(r.page!), 50);
    });

  const targetRail = v?.rails[rail];
  const canMove = !!plan?.ok && !plan.same && !busy;
  return (
    <Win
      title="Schaltschrank"
      width={780}
      height={560}
      hint={note || undefined}
      error={err}
      onClose={closePanel}
      footer={<Btn onClick={closePanel}>Schliessen</Btn>}
    >
      {!ov ? (
        <Note>Schaltschrank wird gelesen …</Note>
      ) : !ov.is_project ? (
        <Note>Die Schaltschrank-Ansicht gibt es nur in Projekten (.ewf).</Note>
      ) : (
        <>
          <Section>Ansicht</Section>
          {ov.views.length === 0 ? (
            <Note>Das Projekt hat noch keine Schaltschrank-Ansicht. Unten eine anlegen.</Note>
          ) : (
            <>
              <Row label="Schrank">
                <select className="sg-input" value={v?.ort ?? ""} aria-label="Schrank" onChange={(e) => { setOrt(e.target.value); setSel(null); }}>
                  {ov.views.map((x) => (
                    <option key={x.ort} value={x.ort}>{`+${x.ort}, Blatt ${x.page}`}</option>
                  ))}
                </select>
              </Row>
              <div style={{ padding: "0 var(--form-pad)", display: "flex", gap: 8 }}>
                <Btn disabled={busy} onClick={() => void update()} title="Geräte des Schranks, die noch auf keiner Schiene stehen, auf die Schienen setzen">Aktualisieren</Btn>
                <Btn disabled={!v?.page} onClick={() => v && view.sheet?.scrollToPage(v.page)} title="Zum Blatt springen; dort lassen sich Geräte mit der Maus ziehen">Zum Blatt</Btn>
              </div>
              {v?.error && <div style={{ padding: "0 var(--form-pad)", color: "var(--danger)" }}>{v.error}</div>}
              {v?.rails.map((r) => (
                <div key={r.index}>
                  <div style={{ padding: "6px var(--form-pad) 2px", display: "flex", gap: 12, alignItems: "baseline" }}>
                    <b>{`Schiene ${r.index + 1}`}</b>
                    <span className="sg-muted" style={r.over ? { color: "var(--danger)" } : undefined}>{`${mm(r.used_mm)} von ${mm(r.length_mm)} belegt${r.over ? " (zu voll)" : ""}`}</span>
                  </div>
                  <table className="sg-table" style={{ tableLayout: "fixed" }}>
                    <colgroup><col style={{ width: 40 }} /><col style={{ width: 110 }} /><col /><col style={{ width: 90 }} /></colgroup>
                    <tbody>
                      {r.groups.map((g, i) => (
                        <tr key={g.sym} className={g.sym === sel ? "is-selected" : ""} onClick={() => pick(g.sym)} style={{ cursor: "default" }}>
                          <td className="mono" style={{ paddingLeft: "var(--form-pad)" }}>{i + 1}</td>
                          <td className="mono">{`-${g.tag.replace(/^-/, "")}`}</td>
                          <td style={cell} title={g.typ}>{g.typ || "–"}</td>
                          <td className="mono" style={{ paddingRight: "var(--form-pad)" }}>{mm(g.width_mm)}</td>
                        </tr>
                      ))}
                      {r.groups.length === 0 && <tr><td colSpan={4} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>leer</td></tr>}
                    </tbody>
                  </table>
                </div>
              ))}

              <Section>Gerät verschieben</Section>
              {sel === null || !here ? (
                <Note>Gerät wählen oder im Schaltschrank-Blatt ziehen</Note>
              ) : (
                <>
                  <Note>{`-${here.tag.replace(/^-/, "")} steht auf Schiene ${here.rail + 1}, Platz ${here.pos + 1}`}</Note>
                  <Row label="Schiene">
                    <select className="sg-input" value={rail} aria-label="Zielschiene" onChange={(e) => { setRail(parseInt(e.target.value, 10)); setPlace(9999); }}>
                      {v?.rails.map((r) => (
                        <option key={r.index} value={r.index}>{`Schiene ${r.index + 1}`}</option>
                      ))}
                    </select>
                  </Row>
                  <Row label="Platz">
                    <select className="sg-input" value={Math.min(place, slots(targetRail, sel) - 1)} aria-label="Platz auf der Schiene" onChange={(e) => setPlace(parseInt(e.target.value, 10))}>
                      {Array.from({ length: slots(targetRail, sel) }, (_, i) => (
                        <option key={i} value={i}>{i === slots(targetRail, sel) - 1 ? `${i + 1} (ganz rechts)` : `${i + 1}`}</option>
                      ))}
                    </select>
                  </Row>
                  <div style={{ padding: "0 var(--form-pad)", minHeight: 32, lineHeight: "16px" }}>
                    {plan === null ? null : !plan.ok ? (
                      <span style={{ color: "var(--danger)" }}>{plan.error}</span>
                    ) : plan.same ? (
                      <span className="sg-muted">Das Gerät steht schon dort.</span>
                    ) : (
                      <span style={plan.overfull ? { color: "var(--danger)" } : undefined}>
                        {`Danach: Schiene ${plan.to_rail + 1}, Platz ${plan.position + 1}, ${mm(plan.rails[plan.to_rail]?.used_mm ?? 0)} von ${mm(plan.rails[plan.to_rail]?.length_mm ?? 0)} belegt${plan.overfull ? " (zu voll)" : ""}.`}
                      </span>
                    )}
                  </div>
                  <div style={{ padding: "0 var(--form-pad)", display: "flex", gap: 8 }}>
                    <Btn disabled={busy} onClick={() => void move("left")} title="Ein Gerät nach links, auf derselben Schiene">Nach links</Btn>
                    <Btn disabled={busy} onClick={() => void move("right")} title="Ein Gerät nach rechts, auf derselben Schiene">Nach rechts</Btn>
                    <Btn primary disabled={!canMove} onClick={() => void move("at")}>Verschieben</Btn>
                  </div>
                </>
              )}
            </>
          )}

          <Section>Neue Ansicht anlegen</Section>
          {!ov.form_ok && <div style={{ padding: "0 var(--form-pad)", color: "var(--danger)" }}>Kein Formular für neue Blätter gefunden (Ordner „Formulare“ neben den Symbolen).</div>}
          <Row label="Ort (+)">
            <input className="sg-input sg-mono" value={newOrt} list="cab-free-orts" placeholder="z. B. 3E2" aria-label="Ort" onChange={(e) => setNewOrt(e.target.value)} />
            <datalist id="cab-free-orts">{ov.free_orts.map((o) => <option key={o} value={o} />)}</datalist>
          </Row>
          <Row label="Gehäuse">
            <select className="sg-input" value={housing} aria-label="Gehäuse" onChange={(e) => setHousing(e.target.value)}>
              {housings.length === 0 && <option value="">Keine Gehäuse-Symbole gefunden</option>}
              {housings.map((h) => (
                <option key={h.id} value={h.id}>{`${h.name} (${h.id})`}</option>
              ))}
            </select>
          </Row>
          <Row label="Titel"><input className="sg-input" value={newTitle} placeholder="Schaltkasten" aria-label="Titel des Blatts" onChange={(e) => setNewTitle(e.target.value)} /></Row>
          <div style={{ padding: "0 var(--form-pad)" }}>
            <Btn primary disabled={busy || !newOrt.trim() || !housing || !ov.form_ok} onClick={() => void create()} title="Neues Blatt mit Gehäuse, Hutschienen und Kanälen; die Geräte des Orts kommen auf die Schienen">Ansicht anlegen</Btn>
          </div>
        </>
      )}
    </Win>
  );
}

// ================================================================== Auswertungen

/** Tabelle mit Kopf; zeigt höchstens `max` Zeilen. */
function DataTable({ headers, rows, max = 400 }: { headers: string[]; rows: string[][]; max?: number }) {
  return (
    <div style={{ overflow: "auto", maxWidth: "100%" }}>
      <table className="sg-table" style={{ width: "max-content", minWidth: "100%" }}>
        <thead>
          <tr>
            {headers.map((h, i) => (
              <th key={i} style={i === 0 ? { paddingLeft: "var(--form-pad)" } : undefined}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.slice(0, max).map((r, i) => (
            <tr key={i}>
              {r.map((c, j) => (
                <td key={j} style={{ ...(j === 0 ? { paddingLeft: "var(--form-pad)" } : null), maxWidth: 280, ...cell }} title={c}>{c}</td>
              ))}
            </tr>
          ))}
          {rows.length === 0 && <tr><td colSpan={headers.length} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Keine Zeilen.</td></tr>}
        </tbody>
      </table>
      {rows.length > max && <Note>{`${max} von ${rows.length} Zeilen gezeigt. Der CSV-Export enthält alle.`}</Note>}
    </div>
  );
}

export function EvalPanel() {
  const [kinds, setKinds] = useState<{ id: string; title: string; description: string; sheet: boolean }[]>([]);
  const [id, setId] = useState("geraete");
  const [data, setData] = useState<ListData | null>(null);
  const [parts, setParts] = useState<PartsOverview | null>(null);
  const [cabIdx, setCabIdx] = useState(0);
  const [q, setQ] = useState("");
  const [note, setNote] = useState("");
  const { err, busy, run } = useAction();

  useEffect(() => {
    void run(async () => setKinds(await evals.kinds()));
  }, []);
  const load = (kind: string) =>
    run(async () => {
      setData(null);
      setParts(null);
      if (kind === "bauteile") {
        setParts(await evals.parts());
        setCabIdx(0);
      } else {
        setData(await evals.data(kind));
      }
    });
  useEffect(() => {
    void load(id);
  }, [id]);

  const kind = kinds.find((k) => k.id === id);
  const rows = useMemo(() => {
    if (!data) return [];
    const w = q.toLowerCase().split(/\s+/).filter(Boolean);
    return w.length ? data.rows.filter((r) => w.every((x) => r.join(" ").toLowerCase().includes(x))) : data.rows;
  }, [data, q]);
  const cabinet = parts?.cabinets[Math.min(cabIdx, (parts?.cabinets.length ?? 1) - 1)];

  const exportCsv = () =>
    run(async () => {
      const path = await save({ title: `${kind?.title ?? "Liste"} als CSV speichern`, defaultPath: `${kind?.title ?? "Liste"}.csv`, filters: [{ name: "CSV (Excel)", extensions: ["csv"] }] });
      if (!path) return;
      const n = await evals.exportCsv(id, path);
      setNote(`${kind?.title ?? "Liste"}: ${n} Zeilen nach ${base(path)} geschrieben.`);
    });
  const writeSheet = () =>
    run(async () => {
      const r = await evals.writeParts();
      await afterChange(r);
      setNote(r.message);
    });

  return (
    <Win
      title="Auswertungen"
      width={900}
      height={520}
      hint={note || undefined}
      error={err}
      onClose={closePanel}
      footer={<Btn onClick={closePanel}>Schliessen</Btn>}
    >
      <div style={{ display: "flex", gap: 8, alignItems: "center", padding: "0 var(--form-pad)" }}>
        <select className="sg-input" style={{ width: 220 }} value={id} aria-label="Auswertung" onChange={(e) => { setId(e.target.value); setQ(""); setNote(""); }}>
          {kinds.map((k) => (
            <option key={k.id} value={k.id}>{k.title}</option>
          ))}
        </select>
        {id !== "bauteile" && <input className="sg-input" style={{ width: 220 }} value={q} placeholder="Suchen" aria-label="Suchen" onChange={(e) => setQ(e.target.value)} />}
        <span style={{ flex: 1 }} />
        <Btn disabled={busy} onClick={() => void exportCsv()} title="Semikolon, UTF-8 mit BOM, Excel-tauglich">CSV exportieren …</Btn>
        {kind?.sheet && <Btn disabled={busy} onClick={() => void writeSheet()} title="Bauteilliste als Tabellenblatt ins Schema schreiben; erneut schreiben ersetzt das Blatt">Tabellenblatt schreiben</Btn>}
      </div>
      {kind && <Note>{kind.description}</Note>}

      {id === "datenpunkte" && (
        <div style={{ padding: "0 var(--form-pad)" }}>
          <Btn onClick={() => openPanel("io.module")} title="Steuergeräte (DDC, SPS) festlegen, deren Kanäle die Datenpunkte bilden">Steuergeräte festlegen …</Btn>
        </div>
      )}

      {data && (
        <>
          <Note>{q ? `${rows.length} von ${data.rows.length} Zeilen` : `${data.rows.length} Zeilen`}</Note>
          <DataTable headers={data.headers} rows={rows} />
        </>
      )}

      {parts && (
        <>
          {parts.cabinets.length === 0 ? (
            <Note>Keine Geräte im Projekt.</Note>
          ) : (
            <>
              <Row label="Schrank">
                <select className="sg-input" value={cabIdx} aria-label="Schrank" onChange={(e) => setCabIdx(parseInt(e.target.value, 10))}>
                  {parts.cabinets.map((c, i) => (
                    <option key={c.cabinet} value={i}>{c.label}</option>
                  ))}
                </select>
              </Row>
              {cabinet && (
                <>
                  <Note>{`${cabinet.parts.length} Positionen, Preis ${money(cabinet.total_price)}, Masse ${cabinet.total_mass.toFixed(1)} kg, Breite ${Math.round(cabinet.total_width)} mm, ${cabinet.missing_price} ohne Preis`}</Note>
                  <Note>{`Artikeldaten der Hersteller (${parts.articles} Artikel) und ${parts.price_entries} Typen im Artikelstamm`}</Note>
                  <div style={{ overflow: "auto", maxWidth: "100%" }}>
                    <table className="sg-table" style={{ width: "max-content", minWidth: "100%" }}>
                      <thead>
                        <tr>
                          {["Anz.", "Typ", "Bezeichnung", "Hersteller", "Lieferant", "Preis", "Gesamt", "B mm", "kg", "Kennzeichen", "ETIM"].map((h, i) => (
                            <th key={h} style={i === 0 ? { paddingLeft: "var(--form-pad)" } : undefined}>{h}</th>
                          ))}
                        </tr>
                      </thead>
                      <tbody>
                        {cabinet.parts.map((p, i) => (
                          <tr key={i}>
                            <td className="mono" style={{ paddingLeft: "var(--form-pad)" }}>{p.qty}</td>
                            <td className="mono" style={p.unknown ? { color: "var(--danger)" } : undefined} title={p.unknown ? "Nicht in den Artikeldaten" : p.typ}>{p.typ || "–"}</td>
                            <td style={{ ...cell, maxWidth: 220 }} title={p.name}>{p.name}</td>
                            <td style={{ ...cell, maxWidth: 140 }}>{p.maker}</td>
                            <td style={{ ...cell, maxWidth: 140 }}>{p.supplier}</td>
                            <td className="mono">{money(p.price)}</td>
                            <td className="mono">{money(p.total)}</td>
                            <td className="mono">{p.width === null ? "" : Math.round(p.width)}</td>
                            <td className="mono">{p.mass === null ? "" : p.mass.toFixed(2)}</td>
                            <td className="mono" style={{ ...cell, maxWidth: 200 }} title={p.tags.join(" ")}>{p.tags.join(" ")}</td>
                            <td className="mono">{p.etim}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </>
              )}
              <div style={{ padding: "0 var(--form-pad)", display: "flex", gap: 8 }}>
                <Btn onClick={() => { closePanel(); void showTab("artikel"); }} title="Preise, Lieferanten und Artikelnummern im Artikelstamm pflegen, Preislisten einlesen">Artikel …</Btn>
              </div>
            </>
          )}
        </>
      )}
    </Win>
  );
}

// ================================================================== Makros

export function MacroPanel() {
  const selected = useUi((s) => s.selection);
  const [list, setList] = useState<MacroInfo[]>([]);
  const [name, setName] = useState("");
  const [kind, setKind] = useState<"makro" | "netz">("makro");
  const [confirm, setConfirm] = useState("");
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();
  const reload = async () => setList(await macros.list());
  useEffect(() => {
    void run(reload);
  }, []);
  const safe = name.replace(/[;=]/g, "").trim();
  const clash = list.some((m) => m.kind === kind && m.name.toLowerCase() === safe.toLowerCase());
  const saveIt = () =>
    run(async () => {
      const r = await execKernel("insert.macro.save", `name=${safe};art=${kind}`);
      if (!r.ok) {
        setErr(r.message);
        return;
      }
      setNote(r.message);
      setName("");
      await reload();
    });
  const remove = (m: MacroInfo) =>
    run(async () => {
      setNote(await macros.remove(m.kind, m.name));
      setConfirm("");
      await reload();
    });

  return (
    <Win
      title="Makros und Netze"
      width={560}
      height={440}
      hint={note || undefined}
      error={err}
      onClose={closePanel}
      footer={<Btn onClick={closePanel}>Schliessen</Btn>}
    >
      <Section>Speichern</Section>
      <Row label="Art">
        <select className="sg-input" value={kind} aria-label="Art" onChange={(e) => setKind(e.target.value as "makro" | "netz")}>
          <option value="makro">Makro (die Auswahl)</option>
          <option value="netz">Netz (die Auswahl, sonst das ganze Blatt ohne Formular)</option>
        </select>
      </Row>
      <Row label="Name"><input className="sg-input" value={name} autoFocus placeholder="z. B. Motorabgang 3 kW" aria-label="Name" onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && safe && void saveIt()} /></Row>
      <Note under>
        {kind === "makro" ? (selected > 0 ? `${selected} Objekte gewählt.` : "Erst die Objekte wählen, die als Makro gespeichert werden sollen.") : selected > 0 ? `${selected} Objekte gewählt.` : "Nichts gewählt: das ganze Blatt ohne Formular wird als Netz gespeichert."}
        {clash ? " Ein gleichnamiger Eintrag wird ersetzt." : ""}
      </Note>
      <div className="sg-note is-under" style={{ marginTop: 4 }}>
        <Btn primary disabled={busy || !safe || (kind === "makro" && selected === 0)} onClick={() => void saveIt()} title="Das Schema bleibt unverändert; eingefügt wird mit Makro oder Netz im Menüband">Speichern</Btn>
      </div>

      <Section>Gespeichert</Section>
      <table className="sg-table" style={{ tableLayout: "fixed" }}>
        <colgroup><col /><col style={{ width: 70 }} /><col style={{ width: 80 }} /><col style={{ width: 130 }} /></colgroup>
        <tbody>
          {list.map((m) => {
            const key = `${m.kind}:${m.name}`;
            return (
              <tr key={key}>
                <td style={{ ...cell, paddingLeft: "var(--form-pad)" }} title={m.file}>{m.name}</td>
                <td>{m.kind === "makro" ? "Makro" : "Netz"}</td>
                <td className="mono">{`${Math.max(1, Math.round(m.bytes / 1024))} kB`}</td>
                <td style={{ paddingRight: "var(--form-pad)", textAlign: "right" }}>
                  {confirm === key ? (
                    <Btn danger disabled={busy} onClick={() => void remove(m)}>Wirklich löschen</Btn>
                  ) : (
                    <Btn disabled={busy} onClick={() => setConfirm(key)}>Löschen</Btn>
                  )}
                </td>
              </tr>
            );
          })}
          {list.length === 0 && <tr><td colSpan={4} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Noch nichts gespeichert.</td></tr>}
        </tbody>
      </table>
    </Win>
  );
}

export const CABINET_PANELS = { "cab.view": CabinetPanel, "eval.lists": EvalPanel, "insert.macro.save": MacroPanel };
