// Kanal wählen: Doppelklick auf eine SPS-Kanal-Box (oder „Kanal wählen“) öffnet diese Liste beim Zeiger. Alle Kanäle
// aller Karten, die zur Form der Box passen; ein Klick verknüpft (Kennzeichen, Klemmen, Texte und Verweis kommen mit).
// Hängt sich selbst ins Fenster (eigene Wurzel), damit es aus jedem Arbeitsbereich geht.

import { X } from "@phosphor-icons/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { argVal, plc, type ChannelChoice, type ModuleSummary } from "../ipc_plc";
import { plcStore, refresh, run, usePlc } from "./store";
import "./plc.css";

let root: Root | null = null;
let host: HTMLDivElement | null = null;
const last = { x: 400, y: 300 };
window.addEventListener("pointermove", (e) => ((last.x = e.clientX), (last.y = e.clientY)), { capture: true, passive: true });

/** Liste beim Zeiger (oder an der Stelle) öffnen. Holt vorher die Auswahl des Kerns. */
export async function openPick(at?: { x: number; y: number }) {
  await refresh();
  // Karten, die nur im Schema stehen (aus der Bibliothek gesetzt): erst übernehmen, damit sie in der Liste sind
  if (plcStore.get().ov?.orphans) await run("plc.refresh", "");
  if (!host) {
    host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
  }
  root!.render(<Pick key={Date.now()} at={at ?? { ...last }} onClose={closePick} />);
}

export function closePick() {
  root?.render(<></>);
}

const W = 400;
const H = 440;

function Pick({ at, onClose }: { at: { x: number; y: number }; onClose: () => void }) {
  const sel = usePlc((s) => s.ov?.selected ?? null);
  const [q, setQ] = useState("");
  const [hi, setHi] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const choices = sel?.role === "kanal" ? sel.choices : [];
  const rows = useMemo(() => {
    const n = q.trim().toLowerCase();
    return choices.filter((c) => (c.fits || c.current) && (!n || `${c.card} ${c.channel} ${c.typ} ${c.kind} ${c.dp}`.toLowerCase().includes(n)));
  }, [choices, q]);
  const pickable = rows.filter((c) => !c.drawn && !c.current);
  useEffect(() => {
    input.current?.focus();
    const away = (e: PointerEvent) => !box.current?.contains(e.target as Node) && onClose();
    window.addEventListener("pointerdown", away, true);
    return () => window.removeEventListener("pointerdown", away, true);
  }, [onClose]);
  useEffect(() => setHi(0), [q]);
  const take = async (c: ChannelChoice) => {
    if (c.drawn || c.current) return;
    onClose();
    // die Antwort des Kerns steht in der Befehlszeile und im Reiter „SPS“
    await run("plc.link", `station=${c.station};steckplatz=${c.slot};kanal=${argVal(c.channel)}`);
  };
  const key = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") onClose();
    else if (e.key === "ArrowDown") (e.preventDefault(), setHi((h) => Math.min(h + 1, pickable.length - 1)));
    else if (e.key === "ArrowUp") (e.preventDefault(), setHi((h) => Math.max(h - 1, 0)));
    else if (e.key === "Enter" && pickable[hi]) void take(pickable[hi]);
  };
  const left = Math.max(8, Math.min(at.x + 8, window.innerWidth - W - 8));
  const top = Math.max(8, Math.min(at.y + 8, window.innerHeight - H - 8));
  let lastCard = "";
  return (
    <div ref={box} className="sps-pick" style={{ left, top, width: W, maxHeight: H }} role="dialog" aria-label="Kanal wählen" onKeyDown={key}>
      <div className="sps-pick-head">
        <span>{sel?.role === "kanal" ? "Kanal" : "Keine Kanal-Box gewählt"}</span>
        <button type="button" className="sg-btn sg-btn--icon" aria-label="Schliessen" onClick={onClose}>
          <X size={14} />
        </button>
      </div>
      {sel?.role === "kanal" && choices.length === 0 && <div className="sps-pick-empty">Keine Karte</div>}
      {choices.length > 0 && (
        <>
          <div className="sps-pick-bar">
            <input ref={input} className="sg-input" placeholder="Filter" aria-label="Kanäle filtern" value={q} onChange={(e) => setQ(e.target.value)} />
          </div>
          <div className="sps-pick-list" role="listbox">
            {rows.map((c) => {
              const head = c.card !== lastCard;
              lastCard = c.card;
              const busy = !!c.drawn || c.current;
              const k = pickable.indexOf(c);
              return (
                <div key={`${c.card}:${c.channel}`}>
                  {head && (
                    <div className="sps-pick-card">
                      <span className="sg-mono">{c.card}</span> <span className="sg-muted">{c.typ}</span>
                    </div>
                  )}
                  <div
                    role="option"
                    aria-selected={k === hi}
                    aria-disabled={busy}
                    className={`sps-pick-row${k === hi ? " is-hi" : ""}${busy ? " is-busy" : ""}`}
                    title={busy ? (c.current ? "Mit dieser Box verknüpft" : `Schon gezeichnet in /${c.drawn}`) : c.fits ? "Klick verknüpft die Box" : "Klick verknüpft; die Box wird gegen die passende Form getauscht"}
                    onMouseEnter={() => k >= 0 && setHi(k)}
                    onClick={() => void take(c)}
                  >
                    <span className="sg-mono">{c.channel}</span>
                    <span className="sg-mono sg-muted">Kl {c.terminals}</span>
                    <span className="sg-muted">{c.kind}</span>
                    <span className="sg-mono sps-dp">{c.dp || <span className="sg-muted">frei</span>}</span>
                    <span className="sg-mono sg-muted">{c.current ? "diese Box" : c.drawn ? `/${c.drawn}` : c.address != null ? `Adr ${c.address}` : ""}</span>
                  </div>
                </div>
              );
            })}
            {rows.length === 0 && <div className="sps-pick-empty">–</div>}
          </div>
        </>
      )}
      {sel?.role === "kanal" && <AddCard onAdded={() => undefined} />}
    </div>
  );
}

/** Unten im Fenster: fehlt die Karte (z.B. kein DO), hier suchen und in die Station stecken. Die Liste zeigt danach
 *  ihre Kanäle; die Kartenübersicht lässt sich später im Reiter „SPS“ mit dem Fadenkreuz zeichnen. */
function AddCard({ onAdded }: { onAdded: () => void }) {
  const ov = usePlc((s) => s.ov);
  const sel = usePlc((s) => s.sel);
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<ModuleSummary[]>([]);
  const st = ov?.stations.find((x) => x.id === sel && !x.rio) ?? ov?.stations.find((x) => !x.rio);
  useEffect(() => {
    if (!q.trim()) {
      setHits([]);
      return;
    }
    // nur Karten, die in diese Station passen (PCD1 nimmt PCD2-Karten)
    const t = setTimeout(() => void plc.catalog({ query: q, family: st?.family }).then((h) => setHits(h.filter((m) => m.kind === "ea").slice(0, 6))), 80);
    return () => clearTimeout(t);
  }, [q, st?.family]);
  if (!st) return null;
  const put = async (m: ModuleSummary) => {
    setQ("");
    if (await run("plc.module", `aktion=stecken;station=${st.id};typ=${argVal(m.typ)}`)) onAdded();
  };
  return (
    <div className="sps-pick-add">
      <input className="sg-input" placeholder={`Karte stecken (${st.tag})`} aria-label="Karte suchen und in die Station stecken" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.key === "Enter" && hits[0] && void put(hits[0])} />
      {hits.map((m) => (
        <div key={m.typ} className="sps-pick-row" title={`${m.title}
Klick steckt die Karte in ${st.tag}; ihre Kanäle erscheinen oben`} onClick={() => void put(m)}>
          <span className="sg-mono" style={{ gridColumn: "1 / 3" }}>
            {m.typ}
          </span>
          <span className="sps-dp" style={{ gridColumn: "3 / 6" }}>
            {m.summary || m.title}
          </span>
        </div>
      ))}
    </div>
  );
}
