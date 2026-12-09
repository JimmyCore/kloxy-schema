// Reiterzeile mit Kontext-Reiter, darunter das Menüband (Vorbild AutoCAD): dichte Gruppen, Titel unten auf einem Streifen,
// Bauteile als Schaltzeichen (ein Klick setzt, Pfeil wählt die Variante). Die Arbeitsbereich-Wahl steht in der Titelleiste.

import { useEffect, useRef, useState } from "react";
import { ArrowLeft, ArrowRight, CaretDown, CaretUp, Check, Star, X } from "@phosphor-icons/react";
import { command, runCommand, type Command } from "../commands/registry";
import { useSheetPref } from "../sheet";
import { store, useUi } from "../state";
import { CmdIcon } from "./icons";
import { HScroll } from "./HScroll";
import { MENUS, tabsFor, WORKSPACES, type RibbonGroup, type RibbonItem } from "./ribbonLayout";
import { barKeys, currentVariant, dropIndexAt, isArmed, isFav, isFavArmed, loadFavs, loadSymbolNames, moveKey, overBar, partById, placeFav, placePart, placeTerminals, removeKey, resetBar, setFav, showsStd, symbolName, toggleStd, usePartsRev, variantsOf, type BarKey, type Part } from "../symbols/parts";
import { blit, symbolBitmap, symbolBitmapNow } from "../symbols/symbolThumb";
import { PartIcon } from "../symbols/partIcons";
import "./ribbon.css";

/** Erster Satzteil einer Beschreibung (bis Strichpunkt, Gedankenstrich oder Klammer), höchstens gut 80 Zeichen. */
export function brief(d?: string): string {
  if (!d) return "";
  const s = d.split(/;|\s[–(]/)[0].trim();
  return s.length > 84 ? `${s.slice(0, 80).replace(/\s+\S*$/, "")} …` : s;
}

/** Tooltip: Name mit Kürzel, darunter höchstens eine kurze Zeile. */
function tip(c: Command): string {
  return [c.label + (c.keys ? ` (${c.keys})` : ""), c.stage ? "Noch nicht verfügbar" : brief(c.desc)].filter(Boolean).join("\n");
}

const Caret = () => <CaretDown size={8} weight="bold" aria-hidden="true" />;

/** Schliesst bei Klick daneben und Esc. */
function useDismiss(onClose: () => void) {
  useEffect(() => {
    const down = (e: MouseEvent) => {
      if (!(e.target as HTMLElement).closest?.("[data-ribbon-menu]")) onClose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("mousedown", down);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("mousedown", down);
      window.removeEventListener("keydown", key, true);
    };
  }, [onClose]);
}

const popStyle = (at: DOMRect): React.CSSProperties => ({ position: "fixed", top: at.bottom + 2, left: Math.min(at.left, window.innerWidth - 260), width: "auto", minWidth: 220, zIndex: 40, textAlign: "left", fontSize: 13 });

/** Aufklappmenü unter einem Knopf; fest positioniert, weil das Menüband abschneidet. */
function MenuPop({ ids, at, onClose }: { ids: string[]; at: DOMRect; onClose: () => void }) {
  useDismiss(onClose);
  return (
    <div className="sg-menu" role="menu" data-ribbon-menu style={popStyle(at)}>
      {ids.map((id, k) => {
        if (id === "-") return <div key={k} role="separator" className="sg-msep" />;
        const c = command(id);
        const on = !c.stage && c.on?.();
        return (
          <div
            key={id}
            role="menuitem"
            className={`sg-mi${on ? " is-checked" : ""}`}
            style={{ cursor: "pointer", color: c.stage ? "var(--ink-disabled)" : undefined }}
            title={tip(c)}
            onClick={() => {
              onClose();
              runCommand(id);
            }}
          >
            <CmdIcon id={id} />
            <span>{c.label}</span>
            <span className="sg-muted">{c.keys ?? ""}</span>
          </div>
        );
      })}
    </div>
  );
}

/** Pfeil am Knopf: öffnet das Aufklappmenü (Rechteck des ganzen Knopfs als Anker). */
function usePop() {
  const [at, setAt] = useState<DOMRect | null>(null);
  const close = () => setAt(null);
  const toggle = (e: React.MouseEvent) => {
    e.stopPropagation();
    const r = (e.currentTarget.closest("[data-ribbon-split]") ?? e.currentTarget).getBoundingClientRect();
    setAt(at ? null : r);
  };
  return { at, close, toggle };
}

function Big({ id, menu }: { id: string; menu?: boolean }) {
  const c = command(id);
  const on = !c.stage && c.on?.();
  const m = usePop();
  const ids = MENUS[id];
  if (menu && ids) {
    return (
      <div data-ribbon-split className={`sg-rbig is-split${on ? " is-active" : ""}${c.stage ? " is-disabled" : ""}`} title={tip(c)}>
        <button type="button" aria-label={c.label} onClick={() => runCommand(id)}>
          <CmdIcon id={id} size={28} />
        </button>
        <button type="button" aria-haspopup="menu" aria-expanded={!!m.at} aria-label={`${c.label}: Varianten`} onClick={m.toggle}>
          <span>{c.label}</span>
          <Caret />
        </button>
        {m.at && <MenuPop ids={ids} at={m.at} onClose={m.close} />}
      </div>
    );
  }
  return (
    <button type="button" className={`sg-rbig${on ? " is-active" : ""}${c.stage ? " is-disabled" : ""}`} aria-disabled={!!c.stage} title={tip(c)} onClick={() => runCommand(id)}>
      <CmdIcon id={id} size={28} />
      <span>{c.label}</span>
    </button>
  );
}

function Small({ id }: { id: string }) {
  const c = command(id);
  const on = !c.stage && c.on?.();
  const m = usePop();
  const ids = MENUS[id];
  if (ids) {
    return (
      <div data-ribbon-split className="sg-rsplit">
        <button type="button" className={`sg-rsmall${on ? " is-active" : ""}`} title={tip(c)} onClick={() => runCommand(id)}>
          <CmdIcon id={id} />
          {c.label}
        </button>
        <button type="button" className="sg-rsmall" aria-haspopup="menu" aria-expanded={!!m.at} aria-label={`${c.label}: Varianten`} onClick={m.toggle}>
          <Caret />
        </button>
        {m.at && <MenuPop ids={ids} at={m.at} onClose={m.close} />}
      </div>
    );
  }
  return (
    <button type="button" className={`sg-rsmall${on ? " is-active" : ""}`} aria-disabled={!!c.stage} title={tip(c)} style={c.stage ? { color: "var(--ink-disabled)" } : undefined} onClick={() => runCommand(id)}>
      <CmdIcon id={id} />
      {c.label}
    </button>
  );
}

/** Kleiner Knopf ohne Namen (Symbolraster); mit Varianten öffnet ein Rechtsklick das Menü. */
function IconBtn({ id }: { id: string }) {
  const c = command(id);
  const on = !c.stage && c.on?.();
  const m = usePop();
  const ids = MENUS[id];
  return (
    <>
      <button
        type="button"
        data-ribbon-split
        className={`sg-ricon${on ? " is-active" : ""}${c.stage ? " is-disabled" : ""}`}
        aria-label={c.label}
        aria-disabled={!!c.stage}
        title={tip(c) + (ids ? "\nRechtsklick: Varianten" : "")}
        onClick={() => runCommand(id)}
        onContextMenu={(e) => {
          if (!ids) return;
          e.preventDefault();
          m.toggle(e);
        }}
      >
        <CmdIcon id={id} />
      </button>
      {m.at && ids && <MenuPop ids={ids} at={m.at} onClose={m.close} />}
    </>
  );
}

// ------------------------------------------------------------------ Bauteile

/** Schaltzeichen als Bild (Schriftfarbe der Oberfläche), aus dem Zwischenspeicher der Vorschaubilder. */
export function Thumb({ id, size }: { id: string; size: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const cv = ref.current;
    if (!cv) return;
    const now = symbolBitmapNow(id, size);
    if (now !== undefined) {
      blit(cv, now);
      return;
    }
    let alive = true;
    void symbolBitmap(id, size).then((b) => {
      if (alive && ref.current) blit(ref.current, b);
    });
    return () => {
      alive = false;
    };
  }, [id, size]);
  return <canvas ref={ref} aria-hidden="true" />;
}

/** Stern im Menü: Symbol in die Leiste (als Favorit) oder heraus; das Menü bleibt offen. */
function StarBtn({ id }: { id: string }) {
  usePartsRev();
  const on = isFav(id);
  return (
    <button
      type="button"
      className={`sg-star${on ? " is-on" : ""}`}
      aria-label={on ? "Aus der Leiste" : "In die Leiste"}
      title={on ? "Aus der Leiste" : "In die Leiste"}
      onClick={(e) => {
        e.stopPropagation();
        void setFav(id, !on);
      }}
    >
      <Star size={14} weight={on ? "fill" : "regular"} />
    </button>
  );
}

function PartMenu({ p, at, onClose }: { p: Part; at: DOMRect; onClose: () => void }) {
  useDismiss(onClose);
  const cur = currentVariant(p);
  const t = command("tool.terminal");
  return (
    <div className="sg-menu sg-pmenu" role="menu" data-ribbon-menu style={popStyle(at)}>
      {p.terminal && (
        <>
          <div role="menuitem" className="sg-mi" style={{ cursor: "pointer" }} title={tip(t)} onClick={() => { onClose(); void placeTerminals(); }}>
            <CmdIcon id="tool.terminal" size={20} />
            <span>Klemmen auf Leitungen</span>
            <span className="sg-muted">X</span>
          </div>
          <div role="menuitem" className="sg-mi" style={{ cursor: "pointer" }} onClick={() => { onClose(); runCommand("tool.terminal"); }}>
            <span />
            <span>Andere Leiste …</span>
            <span />
          </div>
          <div role="separator" className="sg-msep" />
        </>
      )}
      {variantsOf(p).map((v) => (
        <div key={v} role="menuitemradio" aria-checked={!p.terminal && v === cur} className={`sg-mi${!p.terminal && v === cur ? " is-checked" : ""}`} style={{ cursor: "pointer" }} title={v} onClick={() => { onClose(); void placePart(p, v); }}>
          <Thumb id={v} size={24} />
          <span>{symbolName(v)}</span>
          <StarBtn id={v} />
        </div>
      ))}
    </div>
  );
}

function PartTile({ p }: { p: Part }) {
  usePartsRev();
  useUi((s) => s.tool);
  const m = usePop();
  const sym = currentVariant(p);
  const on = isArmed(p) || (p.terminal && store.get().tool === "terminal");
  const name = p.terminal ? "Klemmen auf Leitungen" : symbolName(sym);
  // gewählte Variante als Kürzel am Bild (3P, 3LN, -22E …), nur wenn sie von der Vorgabe abweicht
  const tag = !p.terminal && sym !== variantsOf(p)[0] ? shortName(symbolName(sym)) : "";
  return (
    <div data-ribbon-split className={`sg-rpart${on ? " is-active" : ""}`}>
      <button type="button" className="pic" aria-label={p.label} title={`${p.label}: ${name}\nPfeil: Varianten`} onClick={() => void (p.terminal ? placeTerminals() : placePart(p))}>
        <PartIcon id={p.id} />
        {tag && <span className="tag">{tag}</span>}
      </button>
      <button type="button" className="name" aria-haspopup="menu" aria-expanded={!!m.at} aria-label={`${p.label}: Varianten`} onClick={m.toggle}>
        <span>{p.label}</span>
        <Caret />
      </button>
      {m.at && <PartMenu p={p} at={m.at} onClose={m.close} />}
    </div>
  );
}

/** Favorit in der Leiste: Bild aus der Bibliothek, Name gekürzt (ganz im Tooltip). */
function FavTile({ id }: { id: string }) {
  usePartsRev();
  useUi((s) => s.tool);
  const name = symbolName(id);
  const on = isFavArmed(id);
  return (
    <div className={`sg-rpart is-fav${on ? " is-active" : ""}`}>
      <button type="button" className="pic" aria-label={name} title={`${name} (${id})`} onClick={() => void placeFav(id)}>
        <Thumb id={id} size={34} />
      </button>
      <button type="button" className="name" title={`${name} (${id})`} onClick={() => void placeFav(id)}>
        <span>{name}</span>
      </button>
    </div>
  );
}

/** Letztes Wort eines Symbolnamens, wenn es ein Kürzel ist („Sicherung 3P“ → „3P“). */
function shortName(n: string): string {
  const w = n.trim().split(/\s+/).pop() ?? "";
  return w.length <= 4 && w !== n ? w : "";
}

/** Rechtsklick auf die Leiste: Eintrag verschieben oder entfernen, Standard-Bauteile, zurücksetzen. */
function BarMenu({ ws, k, x, y, index, count, onClose }: { ws: string; k: BarKey | null; x: number; y: number; index: number; count: number; onClose: () => void }) {
  useDismiss(onClose);
  const std = showsStd(ws);
  const item = (label: string, run: () => void, opts: { off?: boolean; checked?: boolean; icon?: React.ReactNode } = {}) => (
    <div
      role={opts.checked === undefined ? "menuitem" : "menuitemcheckbox"}
      aria-checked={opts.checked}
      aria-disabled={opts.off}
      className="sg-mi"
      style={{ cursor: opts.off ? "default" : "pointer", color: opts.off ? "var(--ink-disabled)" : undefined }}
      onClick={() => {
        if (opts.off) return;
        onClose();
        run();
      }}
    >
      {opts.checked ? <Check size={16} /> : opts.icon ?? <span />}
      <span>{label}</span>
      <span />
    </div>
  );
  return (
    <div className="sg-menu" role="menu" data-ribbon-menu style={{ position: "fixed", top: y + 2, left: Math.min(x, window.innerWidth - 240), width: "auto", minWidth: 220, zIndex: 40, fontSize: 13 }}>
      {k && (
        <>
          {item("Nach links", () => moveKey(ws, k, index - 1), { off: index <= 0, icon: <ArrowLeft size={16} /> })}
          {item("Nach rechts", () => moveKey(ws, k, index + 2), { off: index >= count - 1, icon: <ArrowRight size={16} /> })}
          {item("Aus der Leiste entfernen", () => removeKey(ws, k), { icon: <X size={16} /> })}
          <div role="separator" className="sg-msep" />
        </>
      )}
      {item("Symbol hinzufügen …", () => runCommand("tool.symbol"), { icon: <Star size={16} /> })}
      {item("Standard-Bauteile", () => toggleStd(ws), { checked: std })}
      {item("Leiste zurücksetzen", () => resetBar(ws))}
    </div>
  );
}

/**
 * Bauteil-Leiste: Standard-Bauteile und Favoriten der Blattart. Knöpfe lassen sich ziehen (umstellen), ein Symbol aus dem
 * Symbol-Explorer hierher ziehen legt es als Favorit hinein, Rechtsklick öffnet das Menü der Leiste.
 */
function Parts({ set }: { set: string }) {
  usePartsRev();
  useEffect(() => {
    void loadSymbolNames();
    void loadFavs();
    const f = () => void loadFavs();
    window.addEventListener("focus", f);
    return () => window.removeEventListener("focus", f);
  }, []);
  const [ctx, setCtx] = useState<{ key: BarKey | null; x: number; y: number } | null>(null);
  const [drag, setDrag] = useState<{ key: BarKey; at: number } | null>(null);
  const suppress = useRef(false);
  const keys = barKeys(set);

  const down = (e: React.PointerEvent, key: BarKey) => {
    if (e.button !== 0) return;
    const [x0, y0] = [e.clientX, e.clientY];
    let on = false;
    const root = document.documentElement;
    const move = (m: PointerEvent) => {
      if (!on && Math.hypot(m.clientX - x0, m.clientY - y0) > 6) {
        on = true;
        root.classList.add("sg-bardrag");
      }
      if (on) setDrag({ key, at: dropIndexAt(m.clientX) });
    };
    const up = (u: PointerEvent) => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
      window.removeEventListener("pointercancel", up, true);
      if (!on) return;
      root.classList.remove("sg-bardrag");
      // der Klick nach dem Loslassen setzt nichts
      suppress.current = true;
      window.setTimeout(() => (suppress.current = false), 0);
      if (u.type === "pointerup" && overBar(u.clientX, u.clientY)) moveKey(set, key, dropIndexAt(u.clientX));
      setDrag(null);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
    window.addEventListener("pointercancel", up, true);
  };

  return (
    <div
      className={`sg-rparts${keys.length ? "" : " is-empty"}`}
      data-partbar
      onClickCapture={(e) => {
        if (suppress.current) {
          e.stopPropagation();
          e.preventDefault();
        }
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        const k = (e.target as HTMLElement).closest<HTMLElement>("[data-barkey]")?.dataset.barkey ?? null;
        setCtx({ key: k, x: e.clientX, y: e.clientY });
      }}
    >
      {keys.map((k, i) => {
        const p = k.startsWith("p:") ? partById(set, k.slice(2)) : undefined;
        const cls = `sg-rslot${drag?.key === k ? " is-dragged" : ""}${drag && drag.at === i ? " drop-before" : ""}${drag && drag.at === keys.length && i === keys.length - 1 ? " drop-after" : ""}`;
        return (
          <div key={k} data-barkey={k} className={cls} onPointerDown={(e) => down(e, k)}>
            {p ? <PartTile p={p} /> : <FavTile id={k.slice(2)} />}
          </div>
        );
      })}
      {!keys.length && (
        <button type="button" className="sg-rbig" title="Symbol hinzufügen: Stern im Symbol-Explorer oder Symbol hierher ziehen" onClick={() => runCommand("tool.symbol")}>
          <Star size={28} />
          <span>Leer</span>
        </button>
      )}
      {ctx && <BarMenu ws={set} k={ctx.key} x={ctx.x} y={ctx.y} index={ctx.key ? keys.indexOf(ctx.key) : -1} count={keys.length} onClose={() => setCtx(null)} />}
    </div>
  );
}

// ------------------------------------------------------------------ Gruppen

function Item({ it }: { it: RibbonItem }) {
  if ("big" in it) return <Big id={it.big} menu={it.menu} />;
  if ("parts" in it) return <Parts set={it.parts} />;
  if ("grid" in it)
    return (
      <div className="sg-rgrid">
        {it.grid.map((id) => (
          <IconBtn key={id} id={id} />
        ))}
      </div>
    );
  return (
    <div className="sg-rstack">
      {it.stack.map((id) => (
        <Small key={id} id={id} />
      ))}
    </div>
  );
}

function Groups({ groups }: { groups: RibbonGroup[] }) {
  return (
    <HScroll className="sg-ribbon" trackClassName="sg-ribbon-track" label="Menüband" watch={groups.map((g) => g.label).join(",")} arrowSize={14} reset>
      {groups.map((g, i) => (
        <div key={g.label} style={{ display: "contents" }}>
          {i > 0 && <div className="sg-rsep" />}
          <div className="sg-rgroup">
            <div className="sg-rgroup-body">
              {g.items.map((it, k) => (
                <Item key={k} it={it} />
              ))}
            </div>
            <div className="sg-rgroup-label">{g.label}</div>
          </div>
        </div>
      ))}
    </HScroll>
  );
}

/** Reiter „Auswahl“ (Kontext wie AutoCAD), solange etwas gewählt ist. */
const SELECTION_GROUPS: RibbonGroup[] = [
  { label: "Ändern", items: [{ big: "mod.move" }, { big: "mod.copy" }, { stack: ["mod.rotate", "mod.mirror", "mod.array"] }, { big: "mod.delete" }] },
  { label: "Gerät", items: [{ big: "mod.swap" }] },
  { label: "Ordnen", items: [{ big: "arr.connect" }, { stack: ["arr.wires", "arr.devices", "arr.grid"] }] },
  { label: "Ausrichten", items: [{ grid: ["align.left", "align.hcenter", "align.right", "align.top", "align.vcenter", "align.bottom", "align.hdist", "align.vdist"] }] },
];

/** Arbeitsbereich-Wahl (in der Titelleiste, wie im Schnellzugriff von AutoCAD). */
export function WorkspaceSwitcher() {
  const ws = useUi((s) => s.workspace);
  const auto = useUi((s) => s.autoWorkspace);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  const cur = WORKSPACES.find((w) => w.id === ws)!;
  return (
    <div ref={ref} style={{ position: "relative", display: "flex" }}>
      <button type="button" className="sg-ws" aria-haspopup="menu" aria-expanded={open} title="Arbeitsbereich" onClick={() => setOpen(!open)}>
        <CmdIcon id={cur.cmd} />
        {cur.label}
        <Caret />
      </button>
      {open && (
        <div className="sg-menu" role="menu" style={{ position: "absolute", top: 28, left: 0, zIndex: 50 }}>
          {WORKSPACES.map((w) => (
            <div key={w.id} role="menuitemradio" aria-checked={w.id === ws} className={`sg-mi${w.id === ws ? " is-checked" : ""}`} onClick={() => { runCommand(w.cmd); setOpen(false); }}>
              {w.id === ws ? <Check size={16} /> : <CmdIcon id={w.cmd} />}
              <div>{w.label}</div>
              <span className="sg-key">{command(w.cmd).keys}</span>
            </div>
          ))}
          <div className="sg-msep" />
          <div role="menuitemcheckbox" aria-checked={auto} className="sg-mi" onClick={() => runCommand("ws.auto")}>
            {auto ? <Check size={16} /> : <span />}
            <div>Folgt der Blattart</div>
            <span />
          </div>
        </div>
      )}
    </div>
  );
}

export function Ribbon() {
  const ws = useUi((s) => s.workspace);
  const tabId = useUi((s) => s.ribbonTab);
  const open = useUi((s) => s.ribbonOpen);
  const sel = useUi((s) => s.selection);
  const units = useUi((s) => s.selectionUnits);
  useUi((s) => s.paperDark); // Umschalter im Menüband neu zeichnen
  useUi((s) => s.tagRule); // „Nach Pfad“ auch nach Rückgängig/Wiederholen richtig zeigen
  useSheetPref(); // gewählte Blatt-Vorlage im Aufklappmenü
  useUi((s) => s.ready);
  useUi((s) => s.tool);
  useUi((s) => s.gridSnap);
  useUi((s) => s.autoWorkspace);
  const tabs = tabsFor(ws);
  const showSel = sel > 0;
  const activeTab = tabId === "auswahl" && !showSel ? "start" : tabId;
  const tab = tabs.find((t) => t.id === activeTab) ?? tabs[1];
  const pick = (id: string) => store.set({ ribbonTab: id, ribbonOpen: true });
  return (
    <>
      <div className="sg-rtabs">
        <HScroll className="sg-rtabs-scroll" trackClassName="sg-rtabs-track" role="tablist" label="Reiter des Menübands" cur=".sg-rtab.is-active" watch={`${ws}:${showSel}:${activeTab}`}>
          {tabs.map((t) => (
            <div key={t.id} role="tab" aria-selected={t.id === activeTab} className={`sg-rtab${open && t.id === activeTab ? " is-active" : ""}`} onClick={() => pick(t.id)}>
              {t.label}
            </div>
          ))}
          {showSel && (
            <div className="sg-ctx">
              <span className="cap">Auswahl</span>
              <div role="tab" aria-selected={activeTab === "auswahl"} className={`sg-rtab${open && activeTab === "auswahl" ? " is-active" : ""}`} onClick={() => pick("auswahl")}>
                {units || sel} {(units || sel) === 1 ? "Objekt" : "Objekte"}
              </div>
            </div>
          )}
        </HScroll>
        <button type="button" className="sg-btn sg-btn--icon sg-rcollapse" aria-label={open ? "Menüband einklappen (Strg+F1)" : "Menüband anzeigen (Strg+F1)"} title={open ? "Menüband einklappen (Strg+F1)" : "Menüband anzeigen (Strg+F1)"} onClick={() => runCommand("view.ribbon")}>
          {open ? <CaretUp size={12} /> : <CaretDown size={12} />}
        </button>
      </div>
      {open && <Groups groups={activeTab === "auswahl" ? SELECTION_GROUPS : tab.groups} />}
    </>
  );
}
