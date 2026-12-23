import { activateRow } from "../shell/access";
// Linke Spalte, Reiter „Geräte“: Gerätebaum nach Kennzeichen und Objektliste des Blatts. Die Daten kommen aus dem
// Kern (`kxcore::devtree`); ein Klick wählt im Kern aus (`sel.set`) und springt zur Stelle auf dem Blatt.

import { CaretDown, CaretRight } from "@phosphor-icons/react";
import { useEffect, useMemo, useState } from "react";
import { core } from "../ipc";
import { structure, type DevTree, type PageObjects } from "./ipc_structure";
import { applyFlags, store, useUi, view } from "../state";
import { selectionPatch } from "../selection";

/** Auswahl im Kern setzen (`sel.set`), danach Blatt zeigen, Stelle hervorheben und die Oberfläche nachführen. */
async function selectKernel(page: number, arg: string, at?: [number, number]) {
  try {
    await core.setPage(page);
    const r = await core.execArg("sel.set", arg);
    applyFlags(r.flags);
    if (!r.ok) {
      store.set({ message: r.message });
      return;
    }
    const sh = view.sheet;
    if (at) sh?.focusOn(page, at, [at[0] - 60, at[1] - 24, at[0] + 60, at[1] + 24]);
    else sh?.scrollToPage(page);
    sh?.setSelection(r.selection, page);
    store.set({ ...selectionPatch(r.selection, page), message: r.message });
  } catch (e) {
    store.set({ message: String(e) });
  }
}

/** Das Gerät zum Symbol `sym` auf Blatt `page` wählen und zeigen. */
export const showSymbol = (page: number, sym: number) => selectKernel(page, `blatt=${page};sym=${sym}`);

function Empty({ text }: { text: string }) {
  return <div className="sg-muted" style={{ padding: "12px", lineHeight: "18px" }}>{text}</div>;
}

/** Daten holen, wenn sich das Projekt ändert (`nav` wird nach jeder Änderung neu gesetzt). */
function useKernel<T>(load: () => Promise<T>, deps: unknown[]): T | null {
  const [v, setV] = useState<T | null>(null);
  useEffect(() => {
    let alive = true;
    void load()
      .then((x) => alive && setV(x))
      .catch(() => alive && setV(null));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return v;
}

/** Aufgeklappte Kennzeichen (bleiben beim Wechsel des Reiters erhalten). */
const expanded = new Set<string>();

/** Gerätebaum: Art › Kennzeichen › Symbole. Ein Klick auf ein Kennzeichen wählt sein erstes Symbol und klappt auf. */
export function DeviceTree() {
  const nav = useUi((s) => s.nav);
  const pages = useUi((s) => s.pages);
  const tree: DevTree | null = useKernel(() => structure.deviceTree(), [nav, pages]);
  const [q, setQ] = useState("");
  const [, bump] = useState(0);
  const needle = q.trim().toLowerCase();
  const groups = useMemo(() => {
    if (!tree) return [];
    if (!needle) return tree.groups;
    return tree.groups
      .map((g) => ({ ...g, tags: g.tags.filter((t) => `${t.label} ${t.place} ${t.rows.map((r) => `${r.name} ${r.sign} ${r.typ}`).join(" ")}`.toLowerCase().includes(needle)) }))
      .filter((g) => g.tags.length > 0);
  }, [tree, needle]);
  if (!tree) return <Empty text="Der Gerätebaum wird geladen …" />;
  if (!tree.is_project) return <Empty text="Nur in einem Schema" />;
  if (tree.total === 0) return <Empty text="Keine Geräte mit Kennzeichen" />;
  return (
    <>
      <div style={{ padding: "6px 12px", position: "sticky", top: 0, background: "var(--surface-1)", zIndex: 1 }}>
        <input className="sg-input" placeholder="Kennzeichen suchen …" aria-label="Gerätebaum filtern" value={q} onChange={(e) => setQ(e.target.value)} />
      </div>
      {groups.length === 0 && <Empty text="Kein Kennzeichen passt." />}
      {groups.map((g) => (
        <div key={g.title}>
          <div className="sg-group"><span>{g.title}</span><span>{g.tags.length}</span></div>
          {g.tags.map((t, ti) => {
            const key = `${g.title}|${t.label}|${ti}`;
            const open = !!needle || expanded.has(key);
            const first = t.rows.find((r) => r.page);
            const tagPages = [...new Set(t.rows.map((r) => r.page).filter((p): p is number => !!p))];
            const Caret = open ? CaretDown : CaretRight;
            return (
              <div key={key}>
                <div
                  role="button" tabIndex={0} onKeyDown={activateRow} aria-expanded={open}
                  className="sg-row"
                  title={`${t.label}${t.place ? " " + t.place : ""}, ${t.rows.length} Symbol${t.rows.length === 1 ? "" : "e"}`}
                  onClick={() => {
                    if (!expanded.delete(key)) expanded.add(key);
                    bump((n) => n + 1);
                    if (first?.page) void showSymbol(first.page, first.sym);
                  }}
                >
                  <Caret size={12} style={{ flex: "none", color: "var(--ink-muted)" }} aria-hidden="true" />
                  <span className="sg-mono">{t.label}</span>
                  <span className="label sg-muted">{t.place}</span>
                  <span className="end">{tagPages.slice(0, 3).map((p) => `B${p}`).join(" ")}{tagPages.length > 3 ? " …" : ""}</span>
                </div>
                {open &&
                  t.rows.map((r) => (
                    <div key={r.sym} role="button" tabIndex={0} onKeyDown={activateRow} className="sg-row" style={{ paddingLeft: 40 }} title={`${r.name || r.sign}, Lage ${r.lage}${r.typ ? ", " + r.typ : ""}`} onClick={() => r.page && void showSymbol(r.page, r.sym)}>
                      <span className="label">{r.name || r.sign || `Symbol ${r.sym}`}</span>
                      <span className="end sg-mono">{r.lage}</span>
                    </div>
                  ))}
              </div>
            );
          })}
        </div>
      ))}
    </>
  );
}

/** Aufgeklappte Arten der Objektliste; die Geräte stehen anfangs offen. */
const openKinds = new Set<string>(["device"]);

/** Objekte des gezeigten Blatts nach Typ (Geräte, Leitungen, Texte, Formen, Punkte). Klick wählt und springt. */
export function ObjectList() {
  const page = useUi((s) => s.page || s.pages[0]?.num || 0);
  const nav = useUi((s) => s.nav);
  const o: PageObjects | null = useKernel(() => (page ? structure.pageObjects(page) : Promise.resolve(null)), [page, nav]);
  const [, bump] = useState(0);
  if (!page) return <Empty text="Kein Schema geöffnet." />;
  if (!o || o.page !== page) return <Empty text="Die Objekte werden geladen …" />;
  if (o.groups.length === 0) return <Empty text={`Blatt ${page} hat keine Objekte.`} />;
  return (
    <>
      <div className="sg-group"><span>Blatt {page}</span><span>{o.groups.reduce((n, g) => n + g.total, 0)} Objekte</span></div>
      {o.groups.map((g) => {
        const open = openKinds.has(g.kind);
        const Caret = open ? CaretDown : CaretRight;
        return (
          <div key={g.kind}>
            <div
              role="button" tabIndex={0} onKeyDown={activateRow} aria-expanded={open}
              className="sg-row"
              style={{ fontWeight: 600 }}
              onClick={() => {
                if (!openKinds.delete(g.kind)) openKinds.add(g.kind);
                bump((n) => n + 1);
              }}
            >
              <Caret size={12} style={{ flex: "none", color: "var(--ink-muted)" }} aria-hidden="true" />
              <span className="label">{g.title}</span>
              <span className="end">{g.total}</span>
            </div>
            {open &&
              g.rows.map((r, i) => (
                <div key={i} id={`drawing-object-${page}-${g.kind}-${i}`} role="button" tabIndex={0} onKeyDown={activateRow} className="sg-row" style={{ paddingLeft: 40 }} title={`${r.label}${r.sub ? ", " + r.sub : ""}`} onClick={() => void selectKernel(page, `blatt=${page};ids=${r.ids.join(",")}`, r.at)}>
                  <span className={`label${g.kind === "device" ? " sg-mono" : ""}`}>{r.label}</span>
                  <span className="end">{r.sub}</span>
                </div>
              ))}
            {open && g.total > g.rows.length && <div className="sg-muted" style={{ padding: "2px 40px 6px", fontSize: 11 }}>… {g.total - g.rows.length} weitere (die Liste zeigt die ersten {g.rows.length})</div>}
          </div>
        );
      })}
    </>
  );
}
