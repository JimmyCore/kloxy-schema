// Fenster für Suchen/Ersetzen und die Wahl eines Verweisziels. Die Fachlogik liegt im Kern (`kxcore::search`,
// `kxcore::xlink`); hier stehen nur Eingaben, die Trefferliste und die Sprünge.
//
// „Suchen und Ersetzen“ ist ein schwebendes Fenster ohne Abdunkelung: der Klick auf einen Treffer springt im Blatt
// dahinter zum Text (Blatt, Auswahl, kurzes Aufleuchten), das Fenster bleibt offen.

import { useEffect, useRef, useState } from "react";
import { execKernel } from "../commands/registry";
import { linkChoices } from "../commands/edit";
import { edit, searchArg, type SearchHit } from "../ipc_edit";
import { store } from "../state";
import { closePanel } from "../shell/panels/index";
import { Btn, Win } from "../project/projectUi";

// ================================================================== Suchen und Ersetzen

/** Treffer mit Hervorhebung; lange Texte beginnen kurz vor dem Treffer. */
function HitText({ h }: { h: SearchHit }) {
  // Positionen des Kerns gelten für den Originaltext: dort schneiden; Zeilenumbrüche und Mehrfach-Leerzeichen
  // faltet die Anzeige (white-space: nowrap) von selbst zu einem Leerzeichen
  const chars = Array.from(h.text);
  const from = Math.max(0, h.start - 18);
  const pre = chars.slice(from, h.start).join("");
  const mid = chars.slice(h.start, h.start + h.len).join("");
  const post = chars.slice(h.start + h.len).join("");
  return (
    <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", minWidth: 0 }}>
      {from > 0 ? "…" : ""}
      {pre}
      <mark style={{ background: "var(--select-bg, rgba(90,160,255,.35))", color: "inherit", borderRadius: 2 }}>{mid}</mark>
      {post}
    </span>
  );
}

export function FindPanel() {
  const [text, setText] = useState("");
  const [repl, setRepl] = useState("");
  const [caseOn, setCaseOn] = useState(false);
  const [whole, setWhole] = useState(false);
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [truncated, setTruncated] = useState(false);
  const [sel, setSel] = useState(-1);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const stamp = useRef(0);
  const query = { text, case: caseOn, whole };
  const replaceable = hits.filter((h) => h.replaceable).length;

  /** Trefferliste neu holen; `keep` = Treffer, der gewählt bleiben soll (Blatt und Objekt). */
  const search = async (keep?: { page: number; obj: number }) => {
    const n = ++stamp.current;
    if (!text) {
      setHits([]);
      setSel(-1);
      setTruncated(false);
      return;
    }
    const r = await edit.search({ text, case: caseOn, whole });
    if (n !== stamp.current) return;
    setHits(r.hits);
    setTruncated(r.truncated);
    const i = keep ? r.hits.findIndex((h) => h.page === keep.page && h.obj === keep.obj) : -1;
    setSel(i);
    setNote(r.hits.length ? "" : "Keine Treffer.");
  };

  // Suchen beim Tippen (kurz verzögert)
  useEffect(() => {
    const t = setTimeout(() => void search(), 150);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [text, caseOn, whole]);

  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if (e.key === "Escape") closePanel();
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, []);

  const jump = async (i: number) => {
    const h = hits[i];
    if (!h) return;
    setSel(i);
    const r = await execKernel("edit.find", `seite=${h.page}\nobjekt=${h.obj}`);
    setNote(r.ok ? "" : r.message);
  };
  const step = (d: number) => {
    if (!hits.length) return;
    void jump(sel < 0 ? (d > 0 ? 0 : hits.length - 1) : (sel + d + hits.length) % hits.length);
  };

  const replaceOne = async () => {
    const h = hits[sel];
    if (!h || busy) return;
    setBusy(true);
    try {
      const r = await execKernel("edit.replace", searchArg(query, { replace: repl, page: h.page, obj: h.obj }));
      setNote(r.message);
      await search();
    } finally {
      setBusy(false);
    }
  };
  const replaceAll = async () => {
    if (busy || !replaceable) return;
    setBusy(true);
    try {
      const r = await execKernel("edit.replace", searchArg(query, { replace: repl }));
      setNote(r.message);
      await search();
    } finally {
      setBusy(false);
    }
  };

  const status = note || (hits.length ? `${hits.length}${truncated ? "+" : ""} Treffer${replaceable < hits.length ? `, ${replaceable} ersetzbar` : ""}` : text ? "" : "Suchtext eingeben.");
  const selHit = hits[sel];

  return (
    <div className="sg-pop" role="dialog" aria-label="Suchen und Ersetzen" style={{ position: "fixed", top: "calc(var(--h-title) + var(--h-rtabs) + 8px)", right: 16, width: 420, padding: 0, zIndex: 50, display: "flex", flexDirection: "column" }}>
      <div className="sg-ins-head" style={{ justifyContent: "space-between" }}>
        <b>Suchen und Ersetzen</b>
        <button type="button" className="sg-btn sg-btn--icon" title="Schliessen (Esc)" aria-label="Schliessen" onClick={closePanel}>×</button>
      </div>
      <div style={{ display: "grid", gap: 4, padding: "8px 0" }}>
        <div className="sg-field" style={{ height: 30 }}>
          <label>Suchen</label>
          <input
            className="sg-input"
            autoFocus
            value={text}
            aria-label="Suchtext"
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") step(e.shiftKey ? -1 : 1);
            }}
          />
        </div>
        <div className="sg-field" style={{ height: 30 }}>
          <label>Ersetzen</label>
          <input className="sg-input" value={repl} aria-label="Ersatztext" onChange={(e) => setRepl(e.target.value)} />
        </div>
        <div className="sg-field" style={{ height: 28, gridTemplateColumns: "auto auto" , justifyContent: "start", gap: 16 }}>
          <label className="sg-cb"><input type="checkbox" checked={caseOn} onChange={(e) => setCaseOn(e.target.checked)} />Gross/Klein beachten</label>
          <label className="sg-cb"><input type="checkbox" checked={whole} onChange={(e) => setWhole(e.target.checked)} />Ganzer Text</label>
        </div>
      </div>
      <div role="listbox" aria-label="Treffer" style={{ height: 224, overflow: "auto", borderTop: "1px solid var(--line)", borderBottom: "1px solid var(--line)" }}>
        {hits.map((h, i) => (
          <button
            key={`${h.page}-${h.obj}`}
            type="button"
            role="option"
            aria-selected={i === sel}
            className="sg-mi"
            style={{ display: "grid", gridTemplateColumns: "38px minmax(0,1fr)", gap: 8, width: "100%", height: 28, textAlign: "left", alignItems: "center", background: i === sel ? "var(--surface-2)" : "transparent" }}
            onClick={() => void jump(i)}
          >
            <span className="sg-mono sg-muted">{h.page}</span>
            <HitText h={h} />
          </button>
        ))}
      </div>
      <div className="sg-muted" style={{ height: 24, padding: "0 var(--form-pad)", lineHeight: "24px", overflow: "hidden", whiteSpace: "nowrap", textOverflow: "ellipsis" }}>{status}</div>
      <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, padding: "8px var(--form-pad) 10px", borderTop: "1px solid var(--line)" }}>
        <Btn onClick={() => step(-1)} disabled={!hits.length} title="Vorheriger Treffer (Umschalt+Enter)">Zurück</Btn>
        <Btn onClick={() => step(1)} disabled={!hits.length} title="Nächster Treffer (Enter)">Weiter</Btn>
        <Btn onClick={() => void replaceOne()} disabled={!selHit?.replaceable || busy} title={selHit && !selHit.replaceable ? "Formularfelder und gesperrte Objekte lassen sich nicht ersetzen" : undefined}>Ersetzen</Btn>
        <Btn primary onClick={() => void replaceAll()} disabled={!replaceable || busy}>{`Alle ersetzen${replaceable ? ` (${replaceable})` : ""}`}</Btn>
      </div>
    </div>
  );
}

// ================================================================== Verweis mit mehreren Zielen

export function LinkChoosePanel() {
  const list = linkChoices();
  return (
    <Win title="Springen zu" width={420} hint="Der Verweis führt zu mehreren Stellen. Alt+← kommt zurück." onClose={closePanel} footer={<Btn onClick={closePanel}>Abbrechen</Btn>}>
      <div style={{ display: "grid", maxHeight: 320, overflow: "auto" }}>
        {list.map((c) => (
          <button
            key={c.sym}
            type="button"
            className="sg-mi"
            style={{ width: "100%", textAlign: "left" }}
            onClick={() => {
              closePanel();
              void execKernel("xlink.goto", `sym=${c.sym}`).then((r) => store.set({ message: r.message }));
            }}
          >
            {c.label}
          </button>
        ))}
        {list.length === 0 && <div className="sg-muted" style={{ padding: "6px var(--form-pad)" }}>Keine Ziele.</div>}
      </div>
    </Win>
  );
}

export const SEARCH_PANELS = { "edit.find": FindPanel, "xlink.choose": LinkChoosePanel };
