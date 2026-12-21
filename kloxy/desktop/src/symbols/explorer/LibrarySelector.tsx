import { useMemo, useState } from "react";
import { PencilSimple, Plus } from "@phosphor-icons/react";
import { sections } from "../explorerRows";
import type { SymTree } from "../ipc";
import { folder, LAYOUT_KEY, readLayout, validateLayout, type Folder, type LibraryLayout } from "../personalLibraries";
import { LibraryEditor } from "./LibraryEditor";

function load() {
  try {
    const raw = localStorage.getItem(LAYOUT_KEY);
    return { raw, layout: readLayout(raw), error: "" };
  } catch {
    return { raw: null, layout: { roots: [], active: "" } as LibraryLayout, error: "Eigene Bibliotheken lassen sich nicht lesen. Gespeicherte Daten bleiben erhalten." };
  }
}

export function useLibraries(onSwitch: (key: string) => void) {
  const [state, setState] = useState(load);
  const [edit, setEdit] = useState<{ initial: Folder; focus: string; isNew: boolean } | null>(null);
  const [error, setError] = useState("");
  const { layout } = state;
  const active = layout.roots.find((l) => l.key === layout.active);

  function save(next: LibraryLayout) {
    const issue = validateLayout(next);
    if (issue) return setError(issue);
    try {
      if (state.error || localStorage.getItem(LAYOUT_KEY) !== state.raw) {
        return setError("Bibliotheken wurden ausserhalb dieses Fensters geändert. Bitte die Symbolansicht neu öffnen.");
      }
      const raw = JSON.stringify(next);
      localStorage.setItem(LAYOUT_KEY, raw);
      setState({ raw, layout: next, error: "" });
      setError("");
      setEdit(null);
      onSwitch(next.active);
    } catch {
      setError("Die Bibliothek konnte im lokalen Profil nicht gespeichert werden.");
    }
  }

  function start(focus?: string) {
    const initial = focus && active ? active : folder("Neue Bibliothek");
    setError("");
    setEdit({ initial, focus: focus ?? initial.key, isNew: !focus });
  }

  function finish(next: Folder | null) {
    if (!edit) return;
    const roots = layout.roots.flatMap((l) => l.key === edit.initial.key ? (next ? [next] : []) : [l]);
    if (next && edit.isNew) roots.push(next);
    save({ roots, active: next?.key ?? "" });
  }

  return {
    roots: layout.roots, active, edit, error: state.error || error, start, finish,
    choose: (key: string) => save({ ...layout, active: key }),
    cancel: () => { setEdit(null); setError(""); },
  };
}

export function LibrarySelector({ library, tree }: { library: ReturnType<typeof useLibraries>; tree: SymTree | null }) {
  const { active, roots, edit, error, start, finish, choose, cancel } = library;
  const standard = useMemo(() => edit && tree ? sections(tree, "classes") : null, [edit, tree]);
  return (
    <>
      <div className="se-library" onKeyDown={(e) => e.stopPropagation()}>
        <select aria-label="Symbolbibliothek" value={active?.key ?? ""} onChange={(e) => choose(e.target.value)}>
          <option value="">Kloxy-Standard</option>
          {roots.map((l) => <option value={l.key} key={l.key}>{l.name}</option>)}
        </select>
        {active && <button type="button" className="sg-btn sg-btn--icon" aria-label="Bibliothek bearbeiten" title="Ordner und Symbole bearbeiten" onClick={() => start(active.key)}><PencilSimple size={15} /></button>}
        <button type="button" className="sg-btn sg-btn--icon" disabled={!tree} title="Neue Bibliothek" aria-label="Neue Bibliothek" onClick={() => start()}><Plus size={16} /></button>
      </div>
      {error && !edit && <div className="se-notice" role="alert">{error}</div>}
      {edit && standard && <LibraryEditor {...edit} byId={standard.byId} standard={standard.roots} onSave={finish} onClose={cancel} error={error} />}
    </>
  );
}
