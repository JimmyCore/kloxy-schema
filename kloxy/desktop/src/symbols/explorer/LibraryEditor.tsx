import { useEffect, useMemo, useRef, useState } from "react";
import type { Section, SymEntry } from "../explorerRows";
import { copyFolder, MAX_FOLDER_DEPTH, copyStandard, folder, member, moveFolder, outline, resolveMember, setMember, updateFolder, type Folder } from "../personalLibraries";
import { Thumb } from "./Thumb";
import "./libraryEditor.css";

interface Props {
  initial: Folder;
  focus: string;
  isNew: boolean;
  standard: Section[];
  byId: Map<string, SymEntry>;
  onSave: (next: Folder | null) => void;
  onClose: () => void;
  error: string;
}

export function LibraryEditor({ initial, focus, isNew, standard, byId, onSave, onClose, error }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const [draft, setDraft] = useState(initial);
  const [selected, setSelected] = useState(focus);
  const [query, setQuery] = useState("");
  const [selectedOnly, setSelectedOnly] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [limit, setLimit] = useState(60);
  const rows = useMemo(() => outline(draft), [draft]);
  const { item, parent, depth } = rows.find((r) => r.item.key === selected) ?? rows[0];
  const subtree = useMemo(() => outline(item), [item]);
  const descendants = useMemo(() => new Set(subtree.map((r) => r.item.key)), [subtree]);
  const height = subtree.reduce((max, row) => Math.max(max, row.depth), 0);
  const change = (next: Folder) => setDraft(updateFolder(draft, next));
  const select = (key: string) => {
    setConfirm(false);
    setSelected(key);
    setLimit(60);
  };

  useEffect(() => {
    const el = ref.current!;
    el.showModal();
    return () => el.close();
  }, []);

  const chosen = useMemo(() => {
    const set = new Set<SymEntry>();
    const missing = [];
    for (const s of item.symbols) {
      const e = resolveMember(s, byId);
      if (e) set.add(e);
      else missing.push(s);
    }
    return { set, missing };
  }, [item.symbols, byId]);

  const matches = useMemo(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    return [...(selectedOnly ? chosen.set : byId.values())].filter((e) => {
      if (!words.length) return selectedOnly || !e.sym.shadowed || chosen.set.has(e);
      const text = `${e.sym.id} ${e.sym.name} ${e.sym.meaning.title} ${e.where}`.toLowerCase();
      return words.every((w) => text.includes(w));
    });
  }, [byId, query, selectedOnly, chosen]);

  const addFolder = () => {
    const child = folder("Neuer Ordner");
    change({ ...item, children: [...item.children, child] });
    select(child.key);
  };

  const duplicate = () => {
    if (!parent) return;
    const copy = copyFolder(item, parent.children);
    change({ ...parent, children: [...parent.children, copy] });
    select(copy.key);
  };

  const remove = () => {
    if (!parent) return onSave(null);
    setDraft(moveFolder(draft, item.key, null));
    select(parent.key);
  };

  return (
    <dialog className="se-editor" ref={ref} aria-labelledby="se-editor-title" onCancel={onClose} onKeyDown={(e) => e.stopPropagation()}>
      <header>
        <strong id="se-editor-title">{isNew ? "Neue Symbolbibliothek" : "Symbolbibliothek bearbeiten"}</strong>
        <span>Eigene Ordnung auf diesem Gerät · Originalsymbole bleiben erhalten</span>
      </header>
      <div className="se-columns">
        <div className="se-folders">
          <div className="se-folder-list" aria-label="Ordner">
            {rows.map((r) => (
              <button type="button" key={r.item.key} style={{ paddingLeft: 8 + 14 * r.depth }} aria-pressed={r.item === item} onClick={() => select(r.item.key)}>
                <span>{r.item.name || "Ohne Namen"}</span><small>{r.item.symbols.length}</small>
              </button>
            ))}
          </div>
          <button type="button" disabled={depth >= MAX_FOLDER_DEPTH} onClick={addFolder}>+ Unterordner</button>
          {parent && <button type="button" onClick={duplicate}>Ordner kopieren</button>}
          {isNew && !draft.children.length && !draft.symbols.length && standard.length > 0 && (
            <button type="button" onClick={() => setDraft({ ...draft, children: copyStandard(standard) })}>Kloxy-Vorgabe übernehmen</button>
          )}
        </div>
        <div className="se-members">
          <label>{parent ? "Ordnername" : "Bibliotheksname"}
            <input key={item.key} autoFocus value={item.name} maxLength={100} onFocus={(e) => e.target.select()} onChange={(e) => change({ ...item, name: e.target.value })} />
          </label>
          {parent && <label>Übergeordneter Ordner
            <select value={parent.key} onChange={(e) => setDraft(moveFolder(draft, item.key, e.target.value))}>
              {rows.filter((r) => !descendants.has(r.item.key) && r.depth + 1 + height <= MAX_FOLDER_DEPTH).map((r) => (
                <option key={r.item.key} value={r.item.key}>{"— ".repeat(r.depth)}{r.item.name}</option>
              ))}
            </select>
          </label>}
          <input type="search" aria-label="Verfügbare Symbole suchen" placeholder="Name, Kennung, Geräteart oder Herkunft" value={query} onChange={(e) => { setQuery(e.target.value); setLimit(60); }} />
          <label className="se-check"><input type="checkbox" checked={selectedOnly} onChange={(e) => setSelectedOnly(e.target.checked)} />Nur gewählte Symbole ({item.symbols.length})</label>
          <div className="se-choices" key={item.key + query + selectedOnly}>
            {chosen.missing.map((m) => (
              <label key={m.lib + "|" + m.id} className="se-check" title={m.lib}>
                <input type="checkbox" checked onChange={() => change(setMember(item, m, false))} />{m.id} · Quelle fehlt
              </label>
            ))}
            {!matches.length && !chosen.missing.length && <span>Keine passenden Symbole.</span>}
            {matches.slice(0, limit).map((e) => (
              <label key={e.sym.id} className="se-check" title={e.where}>
                <input type="checkbox" checked={chosen.set.has(e)} onChange={(ev) => change(setMember(item, member(e), ev.target.checked))} />
                <Thumb id={e.sym.id} size={28} />
                <span>{e.sym.name || e.sym.id}<small>{e.sym.id} · {e.source} · {e.sym.meaning.title}</small></span>
              </label>
            ))}
            {matches.length > limit && <button type="button" onClick={() => setLimit(limit + 60)}>Weitere anzeigen ({matches.length - limit})</button>}
          </div>
        </div>
      </div>
      {error && <div role="alert">{error}</div>}
      <footer>
        {confirm ? (
          <>
            <span>«{item.name}» mit Unterordnern entfernen?</span>
            <button type="button" onClick={remove}>Entfernen</button>
            <button type="button" onClick={() => setConfirm(false)}>Behalten</button>
          </>
        ) : (
          <>
            {(parent || !isNew) && <button type="button" onClick={() => setConfirm(true)}>{parent ? "Ordner entfernen …" : "Bibliothek entfernen …"}</button>}
            <span />
            <button type="button" onClick={onClose}>Abbrechen</button>
            <button type="button" className="se-save" onClick={() => onSave(draft)}>Speichern</button>
          </>
        )}
      </footer>
    </dialog>
  );
}
