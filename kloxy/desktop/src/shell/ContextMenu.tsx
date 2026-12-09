// Kontextmenü im Blatt (Rechtsklick im Auswahl-Werkzeug). Der Kern liefert die Einträge (`kxcore::context`); hier steht nur
// das Pop-up am Zeiger: Pfeile, Enter, Esc, Untermenüs, Eingabefeld für Einträge mit Rückfrage. Ein Eintrag ruft den Befehl
// des Registers (ohne Argument) oder den Kernbefehl mit Argument; Einträge `ui.…` sind Handlungen der Oberfläche.

import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { command, execKernel, runCommand } from "../commands/registry";
import { showPotentialAt } from "../commands/check";
import { type ContextMenu, type MenuItem, type Prompt } from "../settings/ipc";
import { store } from "../state";
import { Modal, Row } from "../project/PageDialogs";
import { editSymbolInEditor, saveSelectionAsSymbol } from "../symbols/SymbolEditPanel";
import { openTypical } from "../settings/SettingsPanels";
import { openQuickInsert } from "../symbols/QuickInsert";
import { openSheetTab, openWindowAtCursor } from "./sheetTabs";

// ---------------------------------------------------------------- Zustand (ein Menü zugleich)

interface Open {
  menu: ContextMenu;
  at: { x: number; y: number };
}

let state: Open | null = null;
/** Bildschirmpunkt des letzten Menüs (das Suchfenster «Symbol hier einfügen» öffnet dort) */
let lastAt = { x: 0, y: 0 };
let prompt: { item: MenuItem; p: Prompt } | null = null;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
const subscribe = (f: () => void) => {
  subs.add(f);
  return () => subs.delete(f);
};

/** Menü am Zeiger öffnen (ersetzt ein offenes). */
export function openContextMenu(menu: ContextMenu, at: { x: number; y: number }) {
  state = menu.items.length ? { menu, at } : null;
  lastAt = at;
  emit();
}

/** Eintrag eines Menüs, das die Oberfläche selbst baut (Rechtsklick im Symbol-Explorer). */
export interface LocalItem {
  label: string;
  run?: () => void;
  enabled?: boolean;
  /** Trennlinie statt Eintrag */
  sep?: boolean;
}

/** Handlungen des offenen Oberflächen-Menüs (Argument des Eintrags `ui.local` = Index) */
const locals: (() => void)[] = [];

/** Menü mit Handlungen der Oberfläche am Zeiger öffnen (gleiches Aussehen und gleiche Tasten wie im Blatt). */
export function openLocalMenu(title: string, entries: LocalItem[], at: { x: number; y: number }) {
  locals.length = 0;
  const items: MenuItem[] = entries.map((e) => {
    if (e.sep) return { kind: "sep", label: "", cmd: "", arg: null, keys: "", enabled: false, items: [], prompt: null };
    locals.push(e.run ?? (() => undefined));
    return { kind: "item", label: e.label, cmd: "ui.local", arg: String(locals.length - 1), keys: "", enabled: e.enabled !== false, items: [], prompt: null };
  });
  openContextMenu({ target: "empty", title, page: 0, selection: [], items }, at);
}

function closeContextMenu() {
  if (state) {
    state = null;
    emit();
  }
}

// ---------------------------------------------------------------- Ausführen

/** Argument `"seite,x,y"` der Oberflächen-Einträge. */
const parts = (arg: string | null) => (arg ?? "").split(",").map((v) => parseFloat(v));

/** Einen Eintrag ausführen. Rückfrage zuerst; `ui.…` in der Oberfläche; sonst Kernbefehl mit Argument oder Befehl des Registers. */
function runMenuItem(item: MenuItem) {
  if (item.prompt) {
    prompt = { item, p: item.prompt };
    emit();
    return;
  }
  if (item.cmd === "ui.local") {
    locals[Number(item.arg)]?.();
    return;
  }
  // Symbol-Editor: Symbol des Geräts (`Kennung|Bibliothek`) oder die Auswahl als neues Symbol
  if (item.cmd === "ui.symedit") {
    const [id, lib] = (item.arg ?? "").split("|");
    editSymbolInEditor(id, lib ?? "");
    return;
  }
  if (item.cmd === "ui.symsave") {
    saveSelectionAsSymbol();
    return;
  }
  if (item.cmd === "ui.tab") {
    openSheetTab(Number(item.arg));
    return;
  }
  if (item.cmd === "ui.tabwin") {
    void openWindowAtCursor(Number(item.arg));
    return;
  }
  if (item.cmd.startsWith("ui.")) {
    const [page, x, y] = parts(item.arg);
    if (item.cmd === "ui.typical") openTypical({ page, x, y });
    else if (item.cmd === "ui.symbol") openQuickInsert(lastAt, { page, x, y });
    else if (item.cmd === "ui.potential") void showPotentialAt(page, x, y);
    return;
  }
  if (item.arg !== null) {
    void execKernel(item.cmd, item.arg);
    return;
  }
  try {
    command(item.cmd);
    runCommand(item.cmd);
  } catch {
    // ein Kernbefehl, den das Register nicht kennt
    void execKernel(item.cmd);
  }
}

// ---------------------------------------------------------------- Darstellung

const MENU_W = 236;

function Entry({ item, active, onHover, onRun, sub, openSub, flip, subCur = -1, onSubHover }: { item: MenuItem; active: boolean; onHover: () => void; onRun: () => void; sub: boolean; openSub: boolean; flip: boolean; subCur?: number; onSubHover?: (i: number) => void }) {
  if (item.kind === "sep") return <div className="sg-msep" role="separator" />;
  if (item.kind === "note")
    return (
      <div className="sg-muted" role="presentation" style={{ padding: "5px 12px", fontSize: 11, lineHeight: "14px", userSelect: "none" }}>
        {item.label}
      </div>
    );
  const off = !item.enabled;
  return (
    <div
      role="menuitem"
      aria-disabled={off}
      aria-haspopup={sub ? "menu" : undefined}
      aria-expanded={sub ? openSub : undefined}
      className={`sg-mi${active ? " is-hover" : ""}`}
      style={{ gridTemplateColumns: "1fr auto", padding: "5px 12px", position: "relative", color: off ? "var(--ink-disabled)" : undefined, cursor: off ? "default" : "pointer" }}
      onMouseEnter={onHover}
      onClick={(e) => {
        e.stopPropagation();
        if (!off) onRun();
      }}
    >
      <span style={{ whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>{item.label}</span>
      <span className="sg-muted" style={{ fontSize: 11 }}>{sub ? "›" : item.keys}</span>
      {sub && openSub && (
        <div className="sg-menu" role="menu" style={{ position: "absolute", top: -5, ...(flip ? { right: "100%" } : { left: "100%" }), width: MENU_W + 20, maxHeight: "min(60vh, 380px)", overflowY: "auto", zIndex: 2 }}>
          {item.items.map((c, i) => (
            <Entry key={i} item={c} active={subCur === i} onHover={() => onSubHover?.(i)} onRun={() => { closeContextMenu(); runMenuItem(c); }} sub={false} openSub={false} flip={flip} />
          ))}
        </div>
      )}
    </div>
  );
}

function Menu({ open }: { open: Open }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: open.at.x, top: open.at.y });
  const [cur, setCur] = useState(-1);
  const [subOpen, setSubOpen] = useState(-1);
  const [subCur, setSubCur] = useState(-1);
  const items = open.menu.items;
  const usable = items.map((it, i) => (it.kind === "item" || it.kind === "sub") && it.enabled ? i : -1).filter((i) => i >= 0);
  // in das Fenster schieben
  useLayoutEffect(() => {
    const r = ref.current?.getBoundingClientRect();
    if (!r) return;
    setPos({ left: Math.max(4, Math.min(open.at.x, window.innerWidth - r.width - 4)), top: Math.max(4, Math.min(open.at.y, window.innerHeight - r.height - 4)) });
    ref.current?.focus({ preventScroll: true });
  }, [open]);
  useEffect(() => {
    const close = () => closeContextMenu();
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
    };
  }, []);
  const flip = pos.left + MENU_W + MENU_W + 30 > window.innerWidth;
  const run = (i: number) => {
    const it = items[i];
    if (!it) return;
    if (it.kind === "sub") {
      setSubOpen(i);
      setSubCur(it.items.findIndex((c) => c.kind === "item" && c.enabled));
      return;
    }
    closeContextMenu();
    runMenuItem(it);
  };
  const move = (d: number) => {
    // ein offenes Untermenü hat die Pfeile
    if (subOpen >= 0) {
      const list = items[subOpen].items.map((c, i) => (c.kind === "item" && c.enabled ? i : -1)).filter((i) => i >= 0);
      if (!list.length) return;
      const at = list.indexOf(subCur);
      setSubCur(list[at < 0 ? (d > 0 ? 0 : list.length - 1) : (at + d + list.length) % list.length]);
      return;
    }
    if (!usable.length) return;
    const at = usable.indexOf(cur);
    const next = at < 0 ? (d > 0 ? 0 : usable.length - 1) : (at + d + usable.length) % usable.length;
    setCur(usable[next]);
    setSubOpen(-1);
  };
  return (
    <div style={{ position: "fixed", inset: 0, zIndex: 60 }} onMouseDown={closeContextMenu} onContextMenu={(e) => { e.preventDefault(); closeContextMenu(); }}>
      <div
        ref={ref}
        className="sg-menu"
        role="menu"
        aria-label={open.menu.title || "Kontextmenü"}
        tabIndex={-1}
        style={{ position: "fixed", left: pos.left, top: pos.top, width: MENU_W, outline: "none", maxHeight: "calc(100vh - 8px)", overflowY: "visible" }}
        onMouseDown={(e) => e.stopPropagation()}
        onMouseLeave={() => setCur((c) => (items[subOpen] ? c : -1))}
        onKeyDown={(e) => {
          const stop = () => {
            e.preventDefault();
            e.stopPropagation();
          };
          if (e.key === "Escape") {
            stop();
            if (subOpen >= 0) setSubOpen(-1);
            else closeContextMenu();
          } else if (e.key === "ArrowDown") {
            stop();
            move(1);
          } else if (e.key === "ArrowUp") {
            stop();
            move(-1);
          } else if (e.key === "Home") {
            stop();
            setCur(usable[0] ?? -1);
          } else if (e.key === "End") {
            stop();
            setCur(usable[usable.length - 1] ?? -1);
          } else if (e.key === "ArrowRight" || e.key === "Enter" || e.key === " ") {
            stop();
            if (subOpen >= 0 && e.key !== "ArrowRight") {
              const c = items[subOpen]?.items[subCur];
              if (c && c.enabled) {
                closeContextMenu();
                runMenuItem(c);
              }
            } else if (subOpen < 0 && cur >= 0) run(cur);
          } else if (e.key === "ArrowLeft") {
            stop();
            if (subOpen >= 0) setSubOpen(-1);
            else closeContextMenu();
          } else if (e.key === "Tab") stop();
        }}
      >
        {open.menu.title && (
          <div className="sg-group" style={{ height: 22 }}>
            <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{open.menu.title}</span>
          </div>
        )}
        {items.map((it, i) => (
          <Entry
            key={i}
            item={it}
            active={cur === i}
            onHover={() => {
              if (it.kind === "item" || it.kind === "sub") setCur(i);
              setSubOpen(it.kind === "sub" && it.enabled ? i : -1);
            }}
            onRun={() => run(i)}
            sub={it.kind === "sub"}
            openSub={subOpen === i}
            flip={flip}
            subCur={subOpen === i ? subCur : -1}
            onSubHover={setSubCur}
          />
        ))}
      </div>
    </div>
  );
}

/** Kleines Fenster für Einträge mit Rückfrage („AKS ändern …“). */
function PromptDialog({ item, p }: { item: MenuItem; p: Prompt }) {
  const [v, setV] = useState(p.value);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const close = () => {
    prompt = null;
    emit();
  };
  const go = async () => {
    setBusy(true);
    setErr("");
    try {
      const base = item.arg ? `${item.arg};` : "";
      const r = await execKernel(item.cmd, `${base}${p.key}=${v.trim()}`);
      if (r.ok) close();
      else setErr(r.message);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal title={p.title} action={() => void go()} actionLabel={p.action} disabled={busy || !v.trim()} error={err} onClose={close}>
      <Row label={p.label}>
        <input className="sg-input sg-mono" autoFocus value={v} onChange={(e) => setV(e.target.value)} aria-label={p.label} spellCheck={false} />
      </Row>
    </Modal>
  );
}

/** Einhängen in `App`: zeigt das offene Menü und die Rückfrage. */
export function ContextMenuHost() {
  const open = useSyncExternalStore(subscribe, () => state);
  const ask = useSyncExternalStore(subscribe, () => prompt);
  // ein anderer Dialog oder ein Fenster schliesst das Menü
  useEffect(() => {
    const off = store.subscribe(() => {
      if (store.get().dialog || store.get().panel) closeContextMenu();
    });
    return () => {
      off();
    };
  }, []);
  return (
    <>
      {open && <Menu open={open} />}
      {ask && <PromptDialog item={ask.item} p={ask.p} />}
    </>
  );
}
