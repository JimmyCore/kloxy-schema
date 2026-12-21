// Window "Gebäude und Anlagen": the building structure of the project (site, buildings, floors, rooms, zones) as a
// tree, read from an IFC model or made by hand, rooms taken as locations (++); the plants with trade, progress and the
// parts they serve. Every change is one undo step with the project file.

import { open } from "@tauri-apps/plugin-dialog";
import { Trash } from "@phosphor-icons/react";
import { useEffect, useMemo, useState } from "react";
import { kindOf, onFocus, takeFocus } from "../focus";
import type { CommandOut } from "../../ipc";
import { closePanel } from "../../shell/panels/index";
import { childKind, emptyAddress, mayLieIn, parentChoices, partyFor, plantIn, plantOut, plantProblem, PROGRESS, SPACE_KINDS, spaceIn, spaceLabel, spaceProblem, tree, withParty, type DevicePair, type PlantIn, type Progress, type SpaceIn, type SpaceKind, type StructureOut } from "../buildings";
import { AttributeValues } from "../AttributeValues";
import { PlanningPanel } from "./PlanningPanel";
import { proj } from "../ipc";
import { afterChange, Btn, Note, Section, useAction, Win } from "../projectUi";
import "../buildings.css";

type Tab = "spaces" | "plants";

/** What the form edits: a part or a plant, the one it is (none: new). */
type Edit = { what: "space"; id: string | null; v: SpaceIn } | { what: "plant"; id: string | null; v: PlantIn };

export function BuildingsPanel() {
  const [planning, setPlanning] = useState(false);
  const [st, setSt] = useState<StructureOut | null>(null);
  const [tab, setTab] = useState<Tab>("spaces");
  const [cur, setCur] = useState<Edit | null>(null);
  const [marked, setMarked] = useState<Set<string>>(new Set());
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();

  const load = async (keep?: { what: "space" | "plant"; id: string | null; code?: string }) => {
    const s = await proj.structure();
    setSt(s);
    if (!keep) return;
    if (keep.what === "space") {
      const r = s.spaces.find((x) => x.id === keep.id) ?? s.spaces.find((x) => keep.code && x.code === keep.code);
      setCur(r ? { what: "space", id: r.id, v: spaceIn(r) } : null);
    } else {
      const r = s.plants.find((x) => x.id === keep.id) ?? s.plants.find((x) => keep.code && x.code === keep.code.replace(/^=+/, ""));
      setCur(r ? { what: "plant", id: r.id, v: plantIn(r) } : null);
    }
  };
  const focusOn = (id: string) => {
    const what = kindOf(id) === "plant" ? "plant" : "space";
    setTab(what === "plant" ? "plants" : "spaces");
    return load({ what, id });
  };
  useEffect(() => {
    const f = takeFocus(["plant", "space"]);
    void run(() => (f ? focusOn(f) : load()));
    return onFocus(["plant", "space"], (id) => void run(() => focusOn(id)));
  }, []);

  const rows = useMemo(() => (st ? tree(st.spaces) : []), [st]);
  const spaces = st?.spaces ?? [];
  const plants = st?.plants ?? [];
  const problem = !cur ? "" : cur.what === "space" ? spaceProblem(cur.v, spaces, cur.id) : plantProblem(cur.v, plants, cur.id);

  /** Runs a change, shows its message and reads the structure again keeping the form on `keep`. */
  const change = (f: () => Promise<CommandOut>, keep?: Parameters<typeof load>[0]) =>
    run(async () => {
      const r = await f();
      await afterChange(r);
      setNote(r.ok ? r.message : "");
      if (!r.ok) setErr(r.message);
      await load(r.ok ? keep : cur ? { what: cur.what, id: cur.id } : undefined);
    });

  const message = (ok: boolean, m: string) => {
    setNote(ok ? m : "");
    setErr(ok ? "" : m);
  };

  const importIfc = async () => {
    const file = await open({ multiple: false, title: "IFC-Modell einlesen", filters: [{ name: "IFC", extensions: ["ifc"] }] });
    if (!file || Array.isArray(file)) return;
    await change(() => proj.importIfc(file));
  };
  const newSpace = () => {
    const at = cur?.what === "space" && cur.id ? spaces.find((s) => s.id === cur.id) : undefined;
    const kind: SpaceKind = childKind(at?.kind ?? null);
    setCur({ what: "space", id: null, v: { kind, parent: at && mayLieIn(kind, at.kind) ? at.id : null, code: "", name: "", usage: "", address: emptyAddress(), register_id: "", area_m2: null, height_m: null } });
    setTab("spaces");
  };
  const saveSpace = (e: Extract<Edit, { what: "space" }>) => change(() => proj.spaceSet(e.id, e.v), { what: "space", id: e.id, code: e.v.code.trim() });
  const savePlant = (e: Extract<Edit, { what: "plant" }>) => change(() => proj.plantSet(e.id, plantOut(e.v)), { what: "plant", id: e.id, code: e.v.code.trim() });

  const text = (label: string, value: string, on: (v: string) => void, mono?: boolean) => (
    <label className="sg-bld-row">
      <span>{label}</span>
      <input className={`sg-input${mono ? " sg-mono" : ""}`} value={value} aria-label={label} onChange={(e) => on(e.target.value)} />
    </label>
  );

  const measure = (label: string, value: number | null, fixed: boolean, on: (v: number | null) => void) => (
    <label className="sg-bld-row">
      <span>{label}</span>
      <input
        className="sg-input sg-mono"
        type="number"
        min={0}
        step="any"
        disabled={fixed}
        title={fixed ? "Kommt aus dem IFC-Modell" : undefined}
        value={value ?? ""}
        aria-label={label}
        onChange={(x) => on(x.target.value === "" ? null : Math.max(0, Number(x.target.value)))}
      />
    </label>
  );

  const spaceForm = (e: Extract<Edit, { what: "space" }>) => {
    const set = (patch: Partial<SpaceIn>) => setCur({ ...e, v: { ...e.v, ...patch } });
    const row = e.id ? spaces.find((s) => s.id === e.id) : undefined;
    const parents = parentChoices(spaces, e.v.kind, e.id);
    return (
      <>
        <Section>{e.id ? spaceLabel(e.v) : "Neuer Teil"}</Section>
        <label className="sg-bld-row">
          <span>Art</span>
          <select className="sg-input" value={e.v.kind} aria-label="Art" onChange={(x) => set({ kind: x.target.value as SpaceKind })}>
            {SPACE_KINDS.map(([k, l]) => (
              <option key={k} value={k}>
                {l}
              </option>
            ))}
          </select>
        </label>
        <label className="sg-bld-row">
          <span>Liegt in</span>
          <select className="sg-input" value={e.v.parent ?? ""} aria-label="Liegt in" onChange={(x) => set({ parent: x.target.value || null })}>
            <option value="">(zuoberst)</option>
            {parents.map((p) => (
              <option key={p.id} value={p.id}>
                {p.kind_label} {spaceLabel(p)}
              </option>
            ))}
          </select>
        </label>
        {text("Code", e.v.code, (v) => set({ code: v }), true)}
        {text("Name", e.v.name, (v) => set({ name: v }))}
        {(e.v.kind === "room" || e.v.kind === "zone") && (
          <>
            {text("Nutzung", e.v.usage, (v) => set({ usage: v }))}
            {measure("Fläche m²", e.v.area_m2, !!row?.from_ifc, (v) => set({ area_m2: v }))}
            {measure("Höhe m", e.v.height_m, !!row?.from_ifc, (v) => set({ height_m: v }))}
          </>
        )}
        {(e.v.kind === "site" || e.v.kind === "building") && (
          <>
            {text(e.v.kind === "site" ? "EGRID" : "EGID", e.v.register_id, (v) => set({ register_id: v }), true)}
            {text("Strasse", e.v.address.street, (v) => set({ address: { ...e.v.address, street: v } }))}
            <label className="sg-bld-row">
              <span>PLZ, Ort</span>
              <span className="sg-bld-pair">
                <input className="sg-input sg-mono" value={e.v.address.postcode} aria-label="PLZ" onChange={(x) => set({ address: { ...e.v.address, postcode: x.target.value } })} />
                <input className="sg-input" value={e.v.address.place} aria-label="Ort" onChange={(x) => set({ address: { ...e.v.address, place: x.target.value } })} />
              </span>
            </label>
          </>
        )}
        {row?.location && <Note>Ort der Kennzeichnung: {row.location}</Note>}
        {row?.from_ifc && <Note>Aus dem IFC-Modell: das nächste Einlesen findet den Teil wieder.</Note>}
        {row?.missing && <Note>IFC-Modell: {row.missing}</Note>}
        {e.id && <AttributeValues holder={e.id} onMessage={message} />}
        <div className="sg-bld-acts">
          {e.id && (
            <Btn danger disabled={busy} title="Nur wenn nichts darin liegt, kein Ort und keine Anlage ihn braucht" onClick={() => void change(() => proj.spaceRemove(e.id as string))}>
              Entfernen
            </Btn>
          )}
          <span style={{ flex: 1 }} />
          <Btn primary disabled={busy || !!problem} onClick={() => void saveSpace(e)}>
            {e.id ? "Speichern" : "Anlegen"}
          </Btn>
        </div>
      </>
    );
  };

  const plantForm = (e: Extract<Edit, { what: "plant" }>) => {
    const set = (patch: Partial<PlantIn>) => setCur({ ...e, v: { ...e.v, ...patch } });
    const setPair = (i: number, patch: Partial<DevicePair>) => set({ pairs: e.v.pairs.map((x, j) => (j === i ? { ...x, ...patch } : x)) });
    const row = e.id ? plants.find((x) => x.id === e.id) : undefined;
    const kinds = st?.scope_kinds ?? [];
    const parties = st?.parties ?? [];
    const serves = new Set(e.v.serves);
    return (
      <>
        <Section>{e.id ? `=${e.v.code} ${e.v.name}` : "Neue Anlage"}</Section>
        {text("Code (=)", e.v.code, (v) => set({ code: v }), true)}
        {text("Name", e.v.name, (v) => set({ name: v }))}
        {text("Funktion (==)", e.v.function, (v) => set({ function: v }), true)}
        <label className="sg-bld-row">
          <span>Gewerk</span>
          <select className="sg-input" value={e.v.trade ?? ""} aria-label="Gewerk" onChange={(x) => set({ trade: x.target.value || null })}>
            <option value="">(keines)</option>
            {st?.trades.map(([id, label]) => (
              <option key={id} value={id}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label className="sg-bld-row">
          <span>Stand</span>
          <select className="sg-input" value={e.v.progress} aria-label="Stand" onChange={(x) => set({ progress: x.target.value as Progress })}>
            {PROGRESS.map(([k, l]) => (
              <option key={k} value={k}>
                {l}
              </option>
            ))}
          </select>
        </label>
        <Section>Versorgt</Section>
        <div className="sg-bld-serves" role="group" aria-label="Versorgt">
          {rows.map(({ row, depth }) =>
            row.kind === "site" ? null : (
              <label key={row.id} className="sg-cb" style={{ paddingLeft: depth * 14 }}>
                <input type="checkbox" checked={serves.has(row.id)} onChange={(x) => set({ serves: x.target.checked ? [...e.v.serves, row.id] : e.v.serves.filter((s) => s !== row.id) })} />
                {row.kind_label} {spaceLabel(row)}
              </label>
            ),
          )}
          {!rows.length && <Note>Noch keine Gebäudestruktur.</Note>}
        </div>
        {e.id && <AttributeValues holder={e.id} onMessage={message} />}
        <Section>Leistungen</Section>
        {kinds.map(([k, l]) => (
          <label key={k} className="sg-bld-row">
            <span>{l}</span>
            <select className="sg-input" value={partyFor(e.v.scopes, k)} aria-label={l} onChange={(x) => set({ scopes: withParty(e.v.scopes, k, x.target.value, kinds.map((y) => y[0])) })}>
              <option value="">–</option>
              {parties.map(([id, label]) => (
                <option key={id} value={id}>
                  {label}
                </option>
              ))}
            </select>
          </label>
        ))}
        {!parties.length && <Note>Beteiligte im Projekt-Popover aus dem Adressbuch aufnehmen.</Note>}
        <Section>Geräte mit eigener Leistung</Section>
        <div className="sg-bld-pairs" role="group" aria-label="Geräte mit eigener Leistung">
          <datalist id="sg-bld-tags">
            {(row?.device_tags ?? []).map((t) => (
              <option key={t} value={t} />
            ))}
          </datalist>
          {e.v.pairs.map((x, i) => (
            <div key={i} className="sg-bld-pair-row">
              <input className="sg-input sg-mono" list="sg-bld-tags" value={x.tag} placeholder="Kennzeichen" aria-label="Kennzeichen" onChange={(y) => setPair(i, { tag: y.target.value })} />
              <select className="sg-input" value={x.scope} aria-label="Leistung" onChange={(y) => setPair(i, { scope: y.target.value as DevicePair["scope"] })}>
                {kinds.map(([k, l]) => (
                  <option key={k} value={k}>
                    {l}
                  </option>
                ))}
              </select>
              <select className="sg-input" value={x.party} aria-label="Beteiligter" onChange={(y) => setPair(i, { party: y.target.value })}>
                <option value="">–</option>
                {parties.map(([id, label]) => (
                  <option key={id} value={id}>
                    {label}
                  </option>
                ))}
              </select>
              <button type="button" className="sg-btn sg-btn--icon" aria-label={`-${x.tag} entfernen`} onClick={() => set({ pairs: e.v.pairs.filter((_, j) => j !== i) })}>
                <Trash size={13} />
              </button>
            </div>
          ))}
          <div>
            <Btn disabled={!parties.length} title="Ein Gerät dieser Anlage, das ein anderer Beteiligter liefert, montiert, verdrahtet oder in Betrieb nimmt" onClick={() => set({ pairs: [...e.v.pairs, { tag: "", scope: "supply", party: "" }] })}>
              Gerät hinzufügen
            </Btn>
          </div>
        </div>
        <div className="sg-bld-acts">
          {e.id && (
            <Btn danger disabled={busy} onClick={() => void change(() => proj.plantRemove(e.id as string))}>
              Entfernen
            </Btn>
          )}
          <span style={{ flex: 1 }} />
          <Btn primary disabled={busy || !!problem} onClick={() => void savePlant(e)}>
            {e.id ? "Speichern" : "Anlegen"}
          </Btn>
        </div>
      </>
    );
  };

  const toggleMark = (id: string, on: boolean) => {
    const m = new Set(marked);
    if (on) m.add(id);
    else m.delete(id);
    setMarked(m);
  };

  if (planning) return <PlanningPanel back={() => setPlanning(false)} />;
  return (
    <Win
      title="Gebäude und Anlagen"
      width={980}
      height={620}
      bare
      hint={note || undefined}
      error={err || problem}
      onClose={closePanel}
      footer={
        <>
          <Btn disabled={busy} onClick={() => setPlanning(true)}>Anlagenplanung</Btn>
          {tab === "spaces" && (
            <>
              <Btn disabled={busy || !st?.has_project} title="Areal, Gebäude, Geschosse, Räume und Zonen aus einem IFC-Modell; ein zweites Einlesen führt nach" onClick={() => void importIfc()}>
                IFC einlesen …
              </Btn>
              <Btn
                disabled={busy || !marked.size}
                title="Die angehakten Gebäude, Geschosse und Räume als Orte (++) der Kennzeichnung anlegen"
                onClick={() =>
                  void change(async () => {
                    const r = await proj.locationsFrom([...marked]);
                    if (r.ok) setMarked(new Set());
                    return r;
                  })
                }
              >
                Als Orte übernehmen ({marked.size})
              </Btn>
            </>
          )}
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
        </>
      }
    >
      {!st ? (
        <div className="sg-dlg-body">
          <Note>Wird geladen …</Note>
        </div>
      ) : !st.has_project ? (
        <div className="sg-dlg-body">
          <Note>Das Schema gehört zu keinem Projekt: im Projekt-Menü ein Projekt anlegen oder das Schema einem Projekt hinzufügen.</Note>
        </div>
      ) : (
        <div className="sg-bld">
          <div className="sg-bld-list">
            <div className="sg-bld-tabs" role="tablist">
              <button type="button" role="tab" aria-selected={tab === "spaces"} className={`sg-btn${tab === "spaces" ? " is-on" : ""}`} onClick={() => setTab("spaces")}>
                Gebäude ({spaces.length})
              </button>
              <button type="button" role="tab" aria-selected={tab === "plants"} className={`sg-btn${tab === "plants" ? " is-on" : ""}`} onClick={() => setTab("plants")}>
                Anlagen ({plants.length})
              </button>
              <span style={{ flex: 1 }} />
              <button
                type="button"
                className="sg-btn"
                disabled={busy}
                onClick={() => (tab === "spaces" ? newSpace() : setCur({ what: "plant", id: null, v: { code: "", name: "", function: "", trade: null, progress: "planned", serves: [], scopes: [], pairs: [] } }))}
              >
                Neu
              </button>
            </div>
            <div className="sg-bld-rows" role="listbox" aria-label={tab === "spaces" ? "Gebäudestruktur" : "Anlagen"}>
              {tab === "spaces"
                ? rows.map(({ row, depth }) => (
                    <div key={row.id} role="option" aria-selected={cur?.id === row.id} className={`sg-bld-item${cur?.id === row.id ? " is-on" : ""}`} style={{ paddingLeft: 8 + depth * 14 }} onClick={() => setCur({ what: "space", id: row.id, v: spaceIn(row) })}>
                      <input type="checkbox" aria-label={`${spaceLabel(row)} als Ort`} disabled={row.kind === "site" || row.kind === "zone" || !!row.location} checked={marked.has(row.id)} onClick={(x) => x.stopPropagation()} onChange={(x) => toggleMark(row.id, x.target.checked)} />
                      <span className="sg-muted">{row.kind_label}</span>
                      <span>{spaceLabel(row)}</span>
                      {row.location && <span className="sg-muted sg-mono">{row.location}</span>}
                      {row.area_m2 !== null && <span className="sg-muted sg-mono">{row.area_m2} m²</span>}
                      {row.missing && <span className="sg-muted" title={row.missing}>?</span>}
                    </div>
                  ))
                : plants.map((x) => (
                    <div key={x.id} role="option" aria-selected={cur?.id === x.id} className={`sg-bld-item${cur?.id === x.id ? " is-on" : ""}`} onClick={() => setCur({ what: "plant", id: x.id, v: plantIn(x) })}>
                      <span className="sg-mono">={x.code}</span>
                      <span>{x.name}</span>
                      <span className="sg-muted">{x.status}</span>
                      {!x.here && <span className="sg-muted">{x.schematic}</span>}
                    </div>
                  ))}
              {tab === "spaces" && !rows.length && <Note>Noch leer: «IFC einlesen …» oder «Neu».</Note>}
            </div>
          </div>
          <div className="sg-bld-form sg-dlg-body">{!cur ? <Note>Links einen Eintrag wählen.</Note> : cur.what === "space" ? spaceForm(cur) : plantForm(cur)}</div>
        </div>
      )}
    </Win>
  );
}
