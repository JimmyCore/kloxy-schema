import { CaretDown, CaretRight, DotsThree, GearSix, MagnifyingGlass, PencilSimple, Plus, PushPin, PushPinSlash, Robot, SidebarSimple, Trash, X, ArrowElbowDownRight } from "@phosphor-icons/react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { runCommand } from "../commands/registry";
import type { AiAgent, AiStatus, AiTask } from "../ipc";
import { useUi } from "../state";
import { agents as agentApi, type AgentRow } from "./ipc_agents";
import { emptyFilter, sessionList, type SessionFilter } from "./chat/sessionList";
import { shortModel } from "./chat/status";
import "./sessions.css";

export { needsYou, waitsOnOthers } from "./chat/sessionList";
export const GLYPH: Record<AiStatus, string> = { bereit: "·", arbeitet: "⟳", wartet: "◧", fertig: "✓", unterbrochen: "‖" };
export const WORD: Record<AiStatus, string> = { bereit: "bereit", arbeitet: "läuft", wartet: "Vorschlag wartet", fertig: "fertig", unterbrochen: "unterbrochen" };
const DAYS = ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"];

/** Short local time for recent conversations. */
export function when(secs: number): string {
  const d = new Date(secs * 1000);
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, "0");
  if (d.toDateString() === now.toDateString()) return `${two(d.getHours())}:${two(d.getMinutes())}`;
  if (now.getTime() - d.getTime() < 6 * 86400000) return DAYS[d.getDay()];
  return `${two(d.getDate())}.${two(d.getMonth() + 1)}.`;
}


interface Props {
  tasks: AiTask[];
  selectedAgent?: number;
  error: string;
  filter: SessionFilter;
  onFilter: (filter: SessionFilter) => void;
  agents: AiAgent[];
  current: number | null;
  onOpen: (t: AiTask) => void;
  onNew: (agent: number) => void;
  onClose: () => void;
  onRename: (id: number, title: string) => Promise<void>;
  onPin: (id: number, pinned: boolean) => Promise<void>;
  onDelete: (id: number) => Promise<void>;
}



type Menu = { id: number; x: number; y: number };
function SessionActions({ anchor, pinned, close, rename, pin, remove }: {
  anchor: Menu; pinned: boolean; close: () => void; rename: () => void; pin: () => void; remove: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [confirm, setConfirm] = useState(false);
  useLayoutEffect(() => {
    const el = ref.current!;
    const position = () => {
      el.style.left = Math.max(8, Math.min(anchor.x - el.offsetWidth, innerWidth - el.offsetWidth - 8)) + "px";
      el.style.top = Math.max(8, Math.min(anchor.y, innerHeight - el.offsetHeight - 8)) + "px";
    };
    position();
    window.addEventListener("resize", position);
    return () => window.removeEventListener("resize", position);
  }, [anchor, confirm]);
  useEffect(() => {
    const el = ref.current!;
    const outside = (e: Event) => { if (!el.contains(e.target as Node)) close(); };
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape") { e.stopPropagation(); close(); }
    };
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("focusin", outside, true);
    window.addEventListener("scroll", outside, true);
    window.addEventListener("keydown", escape, true);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("focusin", outside, true);
      window.removeEventListener("scroll", outside, true);
      window.removeEventListener("keydown", escape, true);
    };
  }, [close]);
  return createPortal(
    <div ref={ref} className="sg-menu ac-popup tl-menu" role="dialog" aria-label="Chat verwalten">
      <button type="button" autoFocus onClick={pin}>{pinned ? <PushPinSlash /> : <PushPin />}{pinned ? "Lösen" : "Anheften"}</button>
      <button type="button" onClick={rename}><PencilSimple />Umbenennen</button>
      {confirm && <small>Verlauf und Kosten gehen verloren.</small>}
      <button type="button" className="tl-danger" onClick={() => confirm ? remove() : setConfirm(true)}>
        <Trash />{confirm ? "Endgültig löschen" : "Löschen …"}
      </button>
    </div>, document.body);
}

export function TaskList({ tasks, agents, selectedAgent, error, filter, onFilter, current, onOpen, onNew, onClose, onRename, onPin, onDelete }: Props) {
  const editing = useUi(s => s.panel === "ai.agents");
  const [team, setTeam] = useState(false);
  const [details, setDetails] = useState<Map<number, AgentRow>>(new Map());
  useEffect(() => {
    if (editing || !team) return;
    let alive = true;
    void agentApi.overview().then(o => {
      if (alive) setDetails(new Map(o.agents.map(row => [row.agent.id, row])));
    }).catch(() => { if (alive) setDetails(new Map()); });
    return () => { alive = false; };
  }, [editing, team]);
  const [collapsed, setCollapsed] = useState<string[]>([]);
  const [limit, setLimit] = useState(12);
  const [menu, setMenu] = useState<Menu | null>(null);
  const [renaming, setRenaming] = useState<number | null>(null);
  const body = useRef<HTMLDivElement>(null);
  const { names, counts, groups } = useMemo(() => sessionList(tasks, agents, filter), [tasks, agents, filter]);
  const newAgent = filter.agent != null && names.has(filter.agent) ? filter.agent : selectedAgent;
  const menuTask = menu && tasks.find(t => t.id === menu.id);
  const update = (next: SessionFilter) => {
    onFilter(next);
    setCollapsed([]);
    setLimit(12);
    setTeam(false);
    body.current?.scrollTo(0, 0);
  };
  const row = (t: AiTask, child = false) => {
    const agent = names.get(t.agent) ?? `Agent ${t.agent}`;
    const title = t.title || "Ohne Titel";
    const status = t.need || WORD[t.status];
    const hint = [title, agent + " · " + status, t.last, t.cost ? t.cost.toFixed(2) + " $" : ""].filter(Boolean).join("\n");
    const show = (x: number, y: number) => setMenu({ id: t.id, x, y });
    return (
      <div key={t.id} className={`tl-row${child ? " is-child" : ""}${current === t.id ? " is-current" : ""}`}
        onContextMenu={e => { e.preventDefault(); show(e.clientX, e.clientY); }}>
        {child && <ArrowElbowDownRight size={14} aria-label="Unterauftrag" />}
        {renaming === t.id ? (
          <input className="sg-input tl-rename" aria-label="Neuer Titel" defaultValue={t.title} autoFocus
            onFocus={e => e.target.select()}
            onBlur={e => {
              const value = e.target.value.trim();
              setRenaming(null);
              if (value && value !== t.title) void onRename(t.id, value);
            }}
            onKeyDown={e => {
              e.stopPropagation();
              if (e.key === "Escape") e.currentTarget.value = t.title;
              if (e.key === "Escape" || e.key === "Enter") e.currentTarget.blur();
            }} />
        ) : (
          <button type="button" className="tl-open" title={hint} aria-current={t.id === current} onClick={() => onOpen(t)}>
            <span className="tl-line">
              {t.pinned && <PushPin size={12} weight="fill" aria-label="Angeheftet" />}
              <span>{title}</span>
            </span>
            <span className="tl-meta"><strong>{agent}</strong><span>{status}</span><time>{when(t.updated)}</time></span>
          </button>
        )}
        <button type="button" className="tl-more" aria-label={`Aktionen für ${title}`} aria-haspopup="dialog"
          aria-expanded={menu?.id === t.id} title="Chat verwalten"
          onClick={e => { const r = e.currentTarget.getBoundingClientRect(); show(r.right, r.bottom); }}>
          <DotsThree size={18} weight="bold" />
        </button>
      </div>
    );
  };
  const doc = useUi(s => s.docName);
  useEffect(() => {
    if (filter.agent != null && !names.has(filter.agent)) onFilter({ ...filter, agent: null });
  }, [filter, names, onFilter]);
  const filtered = filter.agent !== null || !!filter.query.trim();
  return (
    <aside className="tl" aria-label="Chats im Schema" onKeyDown={e => {
      if (e.key === "Escape" && !menu) {
        e.stopPropagation();
        if (team) setTeam(false);
        else if (filtered) update(emptyFilter);
        else onClose();
      }
    }}>
      <div className="tl-head">
        <button type="button" onClick={onClose} aria-label="Zurück zum Chat" title="Chatliste schliessen"><SidebarSimple size={17} /></button>
        <strong>Chats</strong><span title={doc}>{doc}</span>
      </div>
      <div className="tl-nav">
        <button type="button" className="tl-action tl-new" disabled={newAgent == null}
          onClick={() => newAgent != null && onNew(newAgent)}>
          <Plus size={17} /><span>Neuer Chat</span><small>{newAgent != null && names.get(newAgent)}</small>
        </button>
        <label className="tl-action tl-search">
          <MagnifyingGlass size={17} />
          <input type="search" value={filter.query} placeholder="Chats suchen" aria-label="Chats suchen"
            onChange={e => update({ ...filter, query: e.target.value })} />
        </label>
        <div className="tl-toggle">
          <button type="button" className="tl-action" aria-expanded={team} onClick={() => { setTeam(!team); body.current?.scrollTo(0, 0); }}>
            <Robot size={17} /><span>{filter.agent == null ? "Agenten" : names.get(filter.agent) ?? "Agent"}</span>
            {filter.agent == null && <small>{agents.length}</small>}
            {team ? <CaretDown /> : <CaretRight />}
          </button>
          {filter.agent != null && <button type="button" title="Alle Agenten" aria-label="Agentenfilter entfernen"
            onClick={() => update({ ...filter, agent: null })}><X size={14} /></button>}
        </div>
      </div>
      <div className="tl-body" ref={body}>
        {error && <div className="tl-error" role="alert">{error}</div>}
        {team && <div className="tl-team">
          <button type="button" aria-pressed={filter.agent == null} onClick={() => update({ ...filter, agent: null })}>
            <span>Alle Agenten</span><small>{tasks.length}</small>
          </button>
          {agents.map(a => {
            const detail = details.get(a.id);
            const model = detail?.agent.builtin ? "Integriert" : shortModel(detail?.model ?? a.model);
            return <button key={a.id} type="button" aria-pressed={filter.agent === a.id}
              title={a.problem || [a.desc, model].filter(Boolean).join(" · ")}
              onClick={() => update({ ...filter, agent: a.id })}>
              <span>{a.name}</span><small>{a.problem ? "Einrichten" : model}</small><small>{counts.get(a.id) ?? 0}</small>
            </button>;
          })}
        </div>}
        {!groups.length && <div className="tl-empty">
          {filtered ? "Keine passenden Chats" : "Noch keine Chats in diesem Schema"}
          {filtered && <button type="button" onClick={() => update(emptyFilter)}>Alle Chats anzeigen</button>}
        </div>}
        {groups.map(({ label, items }) => {
          const open = !collapsed.includes(label);
          const more = label === "Zuletzt verwendet" && items.length > limit;
          return <section key={label} aria-label={label}>
            <button type="button" className="tl-group" aria-expanded={open}
              onClick={() => setCollapsed(open ? [...collapsed, label] : collapsed.filter(s => s !== label))}>
              {label}{open ? <CaretDown /> : <CaretRight />}<small>{items.length}</small>
            </button>
            {open && (more ? items.slice(0, limit) : items).map(({ task, children }) => (
              <div className="tl-family" key={task.id}>
                {row(task)}
                {children.map(t => row(t, true))}
              </div>
            ))}
            {open && more && <button type="button" className="tl-all" onClick={() => setLimit(items.length)}>Alle anzeigen</button>}
          </section>;
        })}
      </div>
      <button type="button" className="tl-action tl-settings" onClick={() => runCommand("ai.agents")}>
        <GearSix size={16} />Agenten verwalten
      </button>
      {menu && menuTask && <SessionActions key={menu.id} anchor={menu} pinned={menuTask.pinned}
        close={() => setMenu(null)}
        rename={() => { setMenu(null); setRenaming(menu.id); }}
        pin={() => { setMenu(null); void onPin(menu.id, !menuTask.pinned); }}
        remove={() => { setMenu(null); void onDelete(menu.id); }} />}
    </aside>
  );
}
