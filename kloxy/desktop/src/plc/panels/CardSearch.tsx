import { MagnifyingGlass } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { plc, type ModuleSummary, type PlcOverview } from "../ipc";
import { cardArg, cardHits, cardStation, hitBadge, moveHit } from "../plcLogic";
import { run, usePlc } from "../store";

/** Search field: clicking a hit plugs the card into the station and hangs its overview on the pointer. */
export function CardSearch({ ov }: { ov: PlcOverview }) {
  const sel = usePlc((s) => s.sel);
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<ModuleSummary[]>([]);
  const [hi, setHi] = useState(0);
  const st = cardStation(ov.stations, sel);
  useEffect(() => {
    if (!q.trim()) {
      setHits([]);
      return;
    }
    // all families: a CPU is a new PLC, a card goes into the matching one (the core says when none fits)
    const t = setTimeout(() => void plc.catalog({ query: q }).then((h) => setHits(cardHits(h))), 80);
    return () => clearTimeout(t);
  }, [q]);
  useEffect(() => setHi(0), [hits]);
  const take = (m: ModuleSummary) => {
    setQ("");
    void run("plc.card", cardArg(m, st));
  };
  return (
    <div className="sps-search">
      <div className="sps-search-row">
        <MagnifyingGlass size={14} className="sg-muted" />
        <input
          className="sg-input"
          placeholder="Karte"
          aria-label="Karte suchen und stecken"
          value={q}
          onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              setHi((h) => moveHit(h, e.key, hits.length));
            } else if (e.key === "Enter" && hits[hi]) take(hits[hi]);
            else if (e.key === "Escape") setQ("");
          }}
        />
      </div>
      {hits.length > 0 && (
        <div className="sps-hits" role="listbox">
          {hits.map((m, i) => (
            <div key={m.typ} role="option" aria-selected={i === hi} className={`sps-hit${i === hi ? " is-hi" : ""}`} title={m.title} onMouseEnter={() => setHi(i)} onClick={() => take(m)}>
              <span className="sg-mono">{m.typ}</span>
              <span className="sps-ell">{m.summary || m.title}</span>
              {hitBadge(m.kind) ? <span className="sg-muted">{hitBadge(m.kind)}</span> : <span />}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
