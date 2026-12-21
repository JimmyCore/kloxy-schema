// Context menu on the sheet (right click in the select tool). The core delivers the entries (`kxcore::context`); here is
// only the pop-up at the pointer: arrows, Enter, Esc, submenus, input field for entries with a question. An entry calls
// the command of the registry (without argument) or the core command with argument; entries `ui.…` are actions of the UI.

import { useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { command, execKernel, runCommand } from "../commands/registry";
import { showPotentialAt } from "../commands/check";
import { type ContextMenu, type MenuItem, type Prompt } from "../settings/ipc";
import { store } from "../state";
import { Modal, Row } from "../project/PageDialogs";
import { editSymbolInEditor, saveSelectionAsSymbol } from "../symbols/SymbolEditPanel";
import { openTypical } from "../settings/SettingsPanels";
import { openQuickInsert } from "../symbols/QuickInsert";
import { openSheetTab, openWindowAtCursor } from "./sheetTabs";
import { menuAction, menuRows, stepCursor, usableIndexes, usableSubIndexes } from "./contextMenuLogic";

// ---------------------------------------------------------------- State (one menu at a time)

interface Open {
  menu: ContextMenu;
  at: { x: number; y: number };
}

let state: Open | null = null;
/** Screen point of the last menu (the search window "Symbol hier einfügen" opens there) */
let lastAt = { x: 0, y: 0 };
let prompt: { item: MenuItem; p: Prompt } | null = null;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
const subscribe = (f: () => void) => {
  subs.add(f);
  return () => subs.delete(f);
};

/** Open a menu at the pointer (replaces an open one). */
export function openContextMenu(menu: ContextMenu, at: { x: number; y: number }) {
  state = menu.items.length ? { menu, at } : null;
  lastAt = at;
  emit();
}

/** Entry of a menu the UI builds itself (right click in the symbol explorer). */
export interface LocalItem {
  label: string;
  run?: () => void;
  enabled?: boolean;
  /** Separator line instead of an entry */
  sep?: boolean;
}

/** Actions of the open UI menu (argument of the entry `ui.local` = index) */
const locals: (() => void)[] = [];

/** Open a menu with UI actions at the pointer (same look and keys as on the sheet). */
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

// ---------------------------------------------------------------- Running

/** Run an entry. Question first; `ui.…` in the UI; otherwise core command with argument or command of the registry. */
function runMenuItem(item: MenuItem) {
  const a = menuAction(item);
  switch (a.kind) {
    case "prompt":
      prompt = { item, p: a.prompt };
      emit();
      return;
    case "local":
      locals[a.index]?.();
      return;
    case "symedit":
      editSymbolInEditor(a.id, a.lib);
      return;
    case "symsave":
      saveSelectionAsSymbol();
      return;
    case "tab":
      openSheetTab(a.page);
      return;
    case "tabwin":
      void openWindowAtCursor(a.page);
      return;
    case "ui":
      if (a.cmd === "ui.typical") openTypical({ page: a.page, x: a.x, y: a.y });
      else if (a.cmd === "ui.symbol") openQuickInsert(lastAt, { page: a.page, x: a.x, y: a.y });
      else if (a.cmd === "ui.potential") void showPotentialAt(a.page, a.x, a.y);
      return;
    case "kernel":
      void execKernel(a.cmd, a.arg);
      return;
    case "command":
      try {
        command(a.cmd);
        runCommand(a.cmd);
      } catch {
        // a core command the registry does not know
        void execKernel(a.cmd);
      }
  }
}

// ---------------------------------------------------------------- View

const MENU_W = 236;

function Entry({ item, active, onHover, onRun, sub, openSub, flip, subCur = -1, onSubHover }: { item: MenuItem; active: boolean; onHover: () => void; onRun: () => void; sub: boolean; openSub: boolean; flip: boolean; subCur?: number; onSubHover?: (i: number) => void }) {
  const flyout = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const menu = flyout.current;
    if (!menu) return;
    const rect = menu.getBoundingClientRect();
    const top = Math.max(4, Math.min(rect.top, window.innerHeight - rect.height - 4));
    menu.style.top = (menu.offsetTop + top - rect.top) + "px";
  }, [openSub, item]);
  useLayoutEffect(() => {
    if (subCur >= 0) flyout.current?.children[subCur]?.scrollIntoView({ block: "nearest" });
  }, [subCur]);
  if (item.kind === "sep") return <div className="sg-msep" role="separator" />;
  if (item.kind === "note")
    return (
      <div className="sg-muted" role="presentation" style={{ padding: "5px 12px", fontSize: 11, lineHeight: "14px", userSelect: "none", position: "sticky", top: -4, background: "var(--menu-surface)", zIndex: 1 }}>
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
      <span title={item.label} style={{ whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>{item.label}</span>
      <span className="sg-muted" style={{ fontSize: 11 }}>{sub ? "›" : item.keys}</span>
      {sub && openSub && (
        <div ref={flyout} className="sg-menu" role="menu" onClick={e => e.stopPropagation()} style={{ position: "absolute", top: -5, ...(flip ? { right: "100%" } : { left: "100%" }), width: MENU_W + 20, scrollPaddingTop: 32, maxHeight: "min(60vh, 380px)", overflowY: "auto", zIndex: 2 }}>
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
  // CSS highlights the pointer row. Keep its index for a subsequent keyboard action.
  const pointerRow = useRef(-1);
  const pointerSubRow = useRef(-1);
  const [subOpen, setSubOpen] = useState(-1);
  const [subCur, setSubCur] = useState(-1);
  const items = useMemo(() => menuRows(open.menu.items), [open.menu.items]);
  const usable = usableIndexes(items);
  // push into the window
  useLayoutEffect(() => {
    const r = ref.current?.getBoundingClientRect();
    if (!r) return;
    const left = Math.max(4, Math.min(open.at.x, window.innerWidth - r.width - 4));
    const top = Math.max(4, Math.min(open.at.y, window.innerHeight - r.height - 4));
    setPos(previous => previous.left === left && previous.top === top ? previous : { left, top });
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
    if (!it?.enabled) return;
    if (it.kind === "sub") {
      setSubOpen(i);
      setSubCur(it.items.findIndex((c) => c.kind === "item" && c.enabled));
      return;
    }
    closeContextMenu();
    runMenuItem(it);
  };
  const move = (d: number) => {
    // an open submenu has the arrows
    if (subOpen >= 0) {
      const list = usableSubIndexes(items[subOpen].items);
      if (!list.length) return;
      setSubCur(stepCursor(list, subCur >= 0 ? subCur : pointerSubRow.current, d));
      return;
    }
    if (!usable.length) return;
    setCur(stepCursor(usable, cur >= 0 ? cur : pointerRow.current, d));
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
        onMouseLeave={() => {
          pointerRow.current = -1;
          pointerSubRow.current = -1;
          if (subOpen < 0) setCur(-1);
        }}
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
          } else if (e.key === "Home" || e.key === "End") {
            stop();
            const list = subOpen >= 0 ? usableSubIndexes(items[subOpen].items) : usable;
            const next = list.at(e.key === "Home" ? 0 : -1) ?? -1;
            if (subOpen >= 0) setSubCur(next);
            else setCur(next);
          } else if (e.key === "ArrowRight" || e.key === "Enter" || e.key === " ") {
            stop();
            if (subOpen >= 0 && e.key !== "ArrowRight") {
              const c = items[subOpen]?.items[subCur >= 0 ? subCur : pointerSubRow.current];
              if (c && c.enabled) {
                closeContextMenu();
                runMenuItem(c);
              }
            } else if (subOpen < 0) run(cur >= 0 ? cur : pointerRow.current);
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
              pointerRow.current = it.enabled ? i : -1;
              pointerSubRow.current = -1;
              if (cur >= 0) setCur(-1);
              if (subCur >= 0) setSubCur(-1);
              const nextSub = it.kind === "sub" && it.enabled ? i : -1;
              if (subOpen !== nextSub) setSubOpen(nextSub);
            }}
            onRun={() => run(i)}
            sub={it.kind === "sub"}
            openSub={subOpen === i}
            flip={flip}
            subCur={subOpen === i ? subCur : -1}
            onSubHover={(index) => {
              pointerSubRow.current = index;
              if (subCur >= 0) setSubCur(-1);
            }}
          />
        ))}
      </div>
    </div>
  );
}

/** Small window for entries with a question ("AKS ändern …"). */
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

/** Mounted in `App`: shows the open menu and the question. */
export function ContextMenuHost() {
  const open = useSyncExternalStore(subscribe, () => state);
  const ask = useSyncExternalStore(subscribe, () => prompt);
  // another dialog or window closes the menu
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
