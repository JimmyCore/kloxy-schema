// The tree on the left of the settings window: a root per scope (Programm, Firmenstandard, Projekt), the pages below.
// Arrows move, Left and Right fold and unfold, as in any tree; a page with a staged change is marked.

import { CaretDown, CaretRight, GridFour, Palette, Monitor, User, Keyboard, Folder, SlidersHorizontal, Books, ChatCircle, Tag, Users, FileText, Checks } from "@phosphor-icons/react";
import { useEffect, useRef } from "react";
import type { SettingScope } from "./ipc";
import { pageId, type Page, type Root } from "./windowLogic";

const icons: Record<string, typeof GridFour> = {
  drawing: GridFour, sheet_colors: Palette, display: Monitor, account: User, keys: Keyboard, folders: Folder,
  libraries: Books, ai: ChatCircle, tagging: Tag, users: Users, sheets: FileText, checks: Checks,
};

/** One line of the tree: a root or a page. */
type Line = { kind: "root"; root: Root } | { kind: "page"; page: Page };

const lineId = (l: Line): string => (l.kind === "root" ? `root:${l.root.scope}` : pageId(l.page));

interface Props {
  tree: Root[];
  /** the line that has the cursor: a root or a page id */
  cursor: string;
  closed: ReadonlySet<SettingScope>;
  marked: (p: Page) => boolean;
  /** `keyboard`: the cursor stays on the root (to fold it); a click goes to the root's first page */
  onRoot: (scope: SettingScope, keyboard: boolean) => void;
  onPage: (p: Page) => void;
  onFold: (scope: SettingScope, open: boolean) => void;
}

export function SettingsTree({ tree, cursor, closed, marked, onRoot, onPage, onFold }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const lines: Line[] = tree.flatMap((root) => [{ kind: "root", root } as Line, ...(closed.has(root.scope) ? [] : root.pages.map((page) => ({ kind: "page", page }) as Line))]);
  const at = Math.max(0, lines.findIndex((l) => lineId(l) === cursor));
  // the chosen line stays in view (a deep link may choose one further down)
  useEffect(() => {
    box.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [cursor]);
  const go = (l: Line | undefined) => {
    if (!l) return;
    if (l.kind === "root") onRoot(l.root.scope, true);
    else onPage(l.page);
    requestAnimationFrame(() => box.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  };
  const key = (e: React.KeyboardEvent) => {
    const l = lines[at];
    if (!l) return;
    let handled = true;
    if (e.key === "ArrowDown") go(lines[at + 1]);
    else if (e.key === "ArrowUp") go(lines[at - 1]);
    else if (e.key === "Home") go(lines[0]);
    else if (e.key === "End") go(lines[lines.length - 1]);
    else if (e.key === "ArrowLeft") {
      if (l.kind === "root" && !closed.has(l.root.scope)) onFold(l.root.scope, false);
      else if (l.kind === "page") go(lines.find((x) => x.kind === "root" && x.root.scope === l.page.scope));
    } else if (e.key === "ArrowRight") {
      if (l.kind === "root" && closed.has(l.root.scope)) onFold(l.root.scope, true);
      else if (l.kind === "root") go(lines[at + 1]?.kind === "page" ? lines[at + 1] : undefined);
    } else handled = false;
    if (handled) e.preventDefault();
  };
  return (
    <div className="st-tree" role="tree" aria-label="Einstellungen" ref={box} onKeyDown={key}>
      {tree.map((root) => {
        const open = !closed.has(root.scope);
        const rid = `root:${root.scope}`;
        return (
          <div key={root.scope} role="none">
            <div role="treeitem" aria-level={1} aria-expanded={open} aria-selected={cursor === rid} tabIndex={lines[at] && lineId(lines[at]) === rid ? 0 : -1} className="st-node is-root" onClick={() => onRoot(root.scope, false)}>
              <span
                className="st-chev"
                aria-hidden
                onClick={(e) => {
                  e.stopPropagation();
                  onFold(root.scope, !open);
                }}
              >
                {open ? <CaretDown size={12} /> : <CaretRight size={12} />}
              </span>
              <span className="st-node-label">{root.label}</span>
            </div>
            {open && root.pages.length > 0 && (
              <div role="group">
                {root.pages.map((p) => {
                  const id = pageId(p);
                  const Icon = icons[p.area] ?? SlidersHorizontal;
                  return (
                    <div key={id} role="treeitem" aria-level={2} aria-selected={cursor === id} tabIndex={lines[at] && lineId(lines[at]) === id ? 0 : -1} className={`st-node${marked(p) ? " is-staged" : ""}`} onClick={() => onPage(p)}>
                      <Icon size={14} aria-hidden />
                      <span className="st-node-label">{p.label}</span>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}
