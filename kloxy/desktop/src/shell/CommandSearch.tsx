import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { MagnifyingGlass, X } from "@phosphor-icons/react";
import { COMMANDS, runCommand } from "../commands/registry";
import { searchCommands, searchLabel } from "./commandSearchLogic";
import { CmdIcon } from "./icons";
import { navigationIndex } from "./navigation";
import "./commandSearch.css";

export function CommandSearch({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const hits = useMemo(() => searchCommands(COMMANDS, query), [query]);
  const current = hits[index];
  const activeId = current ? "cmd-result-" + index : undefined;
  useLayoutEffect(() => {
    const el = dialog.current!;
    el.showModal();
    el.querySelector("input")?.focus();
    return () => el.close();
  }, []);
  useLayoutEffect(() => {
    if (activeId) document.getElementById(activeId)?.scrollIntoView({ block: "nearest" });
  }, [activeId, query]);

  const close = () => {
    dialog.current?.close();
    onClose();
  };
  const run = (id: string) => {
    if (!dialog.current?.open) return;
    close();
    runCommand(id);
  };
  return (
    <dialog ref={dialog} role="dialog" className="cmd-search" aria-label="Befehl suchen"
      onCancel={e => { e.preventDefault(); close(); }}
      onKeyDown={e => {
        e.stopPropagation();
        if (e.ctrlKey && e.key.toLowerCase() === "k") {
          e.preventDefault();
          dialog.current?.querySelector("input")?.select();
        }
      }}
      onClick={e => { if (e.target === e.currentTarget) close(); }}>
      <div className="cmd-query">
        <MagnifyingGlass size={20} aria-hidden="true" />
        <input role="combobox" aria-label="Befehl suchen" placeholder="Befehl oder Tastenkürzel suchen"
          aria-expanded="true" aria-controls="cmd-results" aria-activedescendant={activeId} aria-autocomplete="list"
          value={query} autoComplete="off" spellCheck={false}
          onChange={e => { setQuery(e.target.value); setIndex(0); }}
          onKeyDown={e => {
            if (e.nativeEvent.isComposing || e.altKey || e.metaKey || e.ctrlKey || e.shiftKey) return;
            if (e.key === "Enter") {
              e.preventDefault();
              if (!e.repeat && current) run(current.id);
            } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              setIndex(i => navigationIndex(e.key, i, hits.length, "vertical") ?? 0);
            }
          }} />
        <button type="button" aria-label="Suche schliessen" title="Schliessen (Esc)" onClick={close}><X size={17} /></button>
      </div>
      <div className="cmd-heading" role="status">
        {!query.trim() ? "Schnellzugriff" : hits.length ? hits.length + " Treffer" : "Kein Treffer. Versuche einen anderen Begriff."}
      </div>
      <div role="listbox" aria-label="Befehle" id="cmd-results">
        {hits.map((c, i) => (
          <div key={c.id} id={"cmd-result-" + i} role="option" aria-selected={index === i}
            title={c.desc || c.cmd}
            onMouseDown={e => e.preventDefault()} onClick={() => run(c.id)}>
            <CmdIcon id={c.id} size={18} />
            <span>{searchLabel(c)}</span>
            {c.keys && <kbd className="sg-key">{c.keys}</kbd>}
          </div>
        ))}
      </div>
      {current && <div className="cmd-info">{current.desc || current.cmd}</div>}
    </dialog>
  );
}
