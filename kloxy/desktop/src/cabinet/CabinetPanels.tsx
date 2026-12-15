// Windows "Schaltschrank" (cab.view) and "Makros" (insert.macro.save). The domain logic is in the core
// (`kxcore::cabinet`, `kxcore::macros`); here are only inputs and display. Dragging devices with the mouse on the sheet
// is in `sheet/cabinetDrag.ts`; this window is the way over lists and numbers. The macro window is in `MacroPanel`.

import { Archive, ListMagnifyingGlass, Stack as StackIcon } from "@phosphor-icons/react";
import { useEffect, useMemo, useState } from "react";
import { cab, type CabinetOverview, type CabViewInfo, type HousingInfo, type MovePlan } from "./ipc";
import { view } from "../state";
import { Row } from "../project/PageDialogs";
import { ICONS } from "../shell/icons";
import { closePanel } from "../shell/panels/index";
import { afterChange, Btn, Note, Section, useAction, Win } from "../project/projectUi";
import { mm, slots } from "./cabinetLogic";
import { MacroPanel } from "./MacroPanel";
import { cell } from "./panelStyle";

Object.assign(ICONS, { "cab.view": Archive, "eval.lists": ListMagnifyingGlass, "insert.macro.save": StackIcon });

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

  // Preview: how the rails would look after the move (the core computes it and restores the state)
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
        <Note>Die Schaltschrank-Ansicht gibt es nur in einem Schema, nicht im Einzelblatt.</Note>
      ) : (
        <>
          <Section>Ansicht</Section>
          {ov.views.length === 0 ? (
            <Note>Das Schema hat noch keine Schaltschrank-Ansicht. Unten eine anlegen.</Note>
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

export const CABINET_PANELS = { "cab.view": CabinetPanel, "insert.macro.save": MacroPanel };
