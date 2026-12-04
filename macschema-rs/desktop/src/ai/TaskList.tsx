// Liste „Aufträge“ der KI-Spalte (K1, docs/ki-agenten-konzept.md 3.1): Gruppen in fester Reihenfolge (Braucht dich, Läuft,
// Angeheftet, Heute, Früher), Suche, Filter nach Agent. Klick öffnet, Rechtsklick: Umbenennen, Anheften, Löschen.
// Der Zustand steht als Zeichen in einem Kästchen und als Wort (keine Farbpunkte, Layout-Regel).

import { Plus } from "@phosphor-icons/react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { AiAgent, AiStatus, AiTask } from "../ipc";

export const GLYPH: Record<AiStatus, string> = { bereit: "·", arbeitet: "⟳", wartet: "◧", fertig: "✓", unterbrochen: "‖" };
export const WORD: Record<AiStatus, string> = { bereit: "bereit", arbeitet: "läuft", wartet: "Vorschlag wartet", fertig: "fertig", unterbrochen: "unterbrochen" };
const DAYS = ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"];

/** Zeit für die Zeile: heute „10:42“, diese Woche „Mo“, sonst „24.11.“. */
export function when(secs: number): string {
  const d = new Date(secs * 1000);
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, "0");
  if (d.toDateString() === now.toDateString()) return `${two(d.getHours())}:${two(d.getMinutes())}`;
  if (now.getTime() - d.getTime() < 6 * 86400000) return DAYS[d.getDay()];
  return `${two(d.getDate())}.${two(d.getMonth() + 1)}.`;
}

/** Wartet auf den Nutzer (Vorschlag, Rückfrage, Plan, Grenze), nicht bloss auf Unteraufträge oder Schreibrecht. */
export const needsYou = (t: AiTask) => t.status === "wartet" && !waitsOnOthers(t);
export const waitsOnOthers = (t: AiTask) => t.status === "wartet" && t.need.startsWith("wartet auf");

function isToday(secs: number) {
  return new Date(secs * 1000).toDateString() === new Date().toDateString();
}

interface Props {
  tasks: AiTask[];
  agents: AiAgent[];
  current: number | null;
  onOpen: (t: AiTask) => void;
  onNew: () => void;
  onClose: () => void;
  onRename: (id: number, title: string) => Promise<void>;
  onPin: (id: number, pinned: boolean) => Promise<void>;
  onDelete: (id: number) => Promise<void>;
}

export function TaskList({ tasks, agents, current, onOpen, onNew, onClose, onRename, onPin, onDelete }: Props) {
  const [q, setQ] = useState("");
  const [agent, setAgent] = useState<number | 0>(0);
  const [menu, setMenu] = useState<{ id: number; x: number; y: number } | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [renaming, setRenaming] = useState<number | null>(null);
  const [draft, setDraft] = useState("");
  const root = useRef<HTMLDivElement>(null);
  const name = (id: number) => agents.find((a) => a.id === id)?.name ?? "Agent";

  useEffect(() => {
    if (!menu) return;
    const close = (e: MouseEvent) => {
      if (!(e.target as HTMLElement).closest?.(".tl-menu")) setMenu(null);
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [menu]);
  useEffect(() => setConfirm(false), [menu?.id]);

  const groups = useMemo(() => {
    const needle = q.trim().toLowerCase();
    // Unteraufträge stehen eingerückt unter ihrem Auftrag, nicht in einer eigenen Gruppe
    const shown = tasks.filter((t) => t.parent == null && (!agent || t.agent === agent) && (!needle || `${t.title} ${t.last}`.toLowerCase().includes(needle)));
    const g: { key: string; label: string; items: AiTask[] }[] = [
      { key: "need", label: "Braucht dich", items: [] },
      { key: "run", label: "Läuft", items: [] },
      { key: "pin", label: "Angeheftet", items: [] },
      { key: "today", label: "Heute", items: [] },
      { key: "older", label: "Früher", items: [] },
    ];
    for (const t of shown) {
      const k = needsYou(t) ? 0 : t.status === "arbeitet" || waitsOnOthers(t) ? 1 : t.pinned ? 2 : isToday(t.updated) ? 3 : 4;
      g[k].items.push(t);
    }
    return g.filter((x) => x.items.length > 0);
  }, [tasks, q, agent]);

  const usedAgents = agents.filter((a) => tasks.some((t) => t.agent === a.id));
  const menuTask = menu ? tasks.find((t) => t.id === menu.id) : undefined;

  const commitRename = async () => {
    if (renaming === null) return;
    const id = renaming;
    setRenaming(null);
    if (draft.trim()) await onRename(id, draft);
  };

  return (
    <div
      ref={root}
      className="tl"
      onKeyDown={(e) => {
        if (e.key === "Escape" && renaming === null) {
          e.stopPropagation();
          if (menu) setMenu(null);
          else onClose();
        }
      }}
    >
      <div className="tl-head">
        <span className="tl-title">Aufträge</span>
        <input className="sg-input tl-search" type="search" value={q} placeholder="Suchen …" aria-label="Aufträge suchen" onChange={(e) => setQ(e.target.value)} autoFocus />
        <button type="button" className="sg-btn sg-btn--icon" aria-label="Neuer Auftrag" title="Neuer Auftrag für den gewählten Agenten" onClick={onNew}>
          <Plus size={16} />
        </button>
      </div>
      <div className="tl-filter">
        <select className="tl-select" value={agent} aria-label="Nach Agent filtern" onChange={(e) => setAgent(Number(e.target.value))}>
          <option value={0}>Alle Agenten</option>
          {usedAgents.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
        </select>
        <span className="sg-muted">{(() => { const n = tasks.filter((t) => t.parent == null).length; return n === 1 ? "1 Auftrag" : `${n} Aufträge`; })()} in diesem Schema</span>
      </div>
      <div className="tl-body" role="list">
        {groups.length === 0 && (
          <div className="sg-muted tl-empty">{tasks.length === 0 ? "Noch keine Aufträge in diesem Schema. Ein Auftrag entsteht, sobald du der KI etwas schreibst." : "Nichts gefunden."}</div>
        )}
        {groups.map((g) => (
          <div key={g.key} role="group" aria-label={g.label}>
            <div className="tl-grp">
              <span>{g.label}</span>
              <span>{g.items.length}</span>
            </div>
            {g.items.flatMap((p) => [p, ...tasks.filter((c) => c.parent === p.id)]).map((t) => (
              <div
                key={t.id}
                role="listitem"
                className={`tl-row${t.id === current ? " is-current" : ""}${t.parent != null ? " is-child" : ""}`}
                onClick={() => renaming !== t.id && onOpen(t)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  const r = root.current?.getBoundingClientRect();
                  setMenu({ id: t.id, x: e.clientX - (r?.left ?? 0), y: e.clientY - (r?.top ?? 0) });
                }}
                title={`${t.title}\n${name(t.agent)}: ${WORD[t.status]}${t.cost > 0 ? `, ${t.cost.toFixed(2)} $` : ""}`}
              >
                <span className="tl-st" aria-label={WORD[t.status]}>{GLYPH[t.status]}</span>
                <span className="tl-text">
                  {renaming === t.id ? (
                    <input
                      className="sg-input tl-rename"
                      value={draft}
                      autoFocus
                      aria-label="Neuer Titel"
                      onClick={(e) => e.stopPropagation()}
                      onChange={(e) => setDraft(e.target.value)}
                      onBlur={() => void commitRename()}
                      onKeyDown={(e) => {
                        e.stopPropagation();
                        if (e.key === "Enter") void commitRename();
                        else if (e.key === "Escape") setRenaming(null);
                      }}
                    />
                  ) : (
                    <span className={`tl-t${t.id === current ? " is-b" : ""}`}>{t.pinned ? "▪ " : ""}{t.title || "Ohne Titel"}</span>
                  )}
                  <span className="tl-sub">{name(t.agent)}: {t.need || WORD[t.status]}{t.last ? `, ${t.last}` : ""}</span>
                </span>
                <span className="tl-when">{when(t.updated)}</span>
              </div>
            ))}
          </div>
        ))}
      </div>
      <div className="tl-foot sg-muted">Rechtsklick: Umbenennen, Anheften, Löschen</div>
      {menu && menuTask && (
        <div className="sg-menu tl-menu" role="menu" style={{ left: Math.min(menu.x, 320 - 210), top: menu.y }}>
          <div role="menuitem" className="sg-mi" onClick={() => { setDraft(menuTask.title); setRenaming(menuTask.id); setMenu(null); }}>
            <span /><div>Umbenennen</div><span />
          </div>
          <div role="menuitem" className="sg-mi" onClick={() => { void onPin(menuTask.id, !menuTask.pinned); setMenu(null); }}>
            <span /><div>{menuTask.pinned ? "Nicht mehr anheften" : "Anheften"}</div><span />
          </div>
          <div className="sep" />
          <div
            role="menuitem"
            className="sg-mi"
            style={confirm ? { color: "var(--danger)" } : undefined}
            onClick={() => {
              if (!confirm) return setConfirm(true);
              void onDelete(menuTask.id);
              setMenu(null);
            }}
          >
            <span /><div>{confirm ? "Wirklich löschen? Nochmals klicken" : "Löschen …"}<small>Verlauf und Kosten des Auftrags sind danach weg.</small></div><span />
          </div>
        </div>
      )}
    </div>
  );
}
