import { CaretRight } from "@phosphor-icons/react";
import type { FolderNode } from "../../settings/ipc";
import type { MenuAt } from "./PageMenu";
import { PageRow } from "./PageRow";
import { collapsed } from "./pagesStorage";

export function FolderRows({ nodes, depth, onMenu, toggle }: { nodes: FolderNode[]; depth: number; onMenu: (m: MenuAt) => void; toggle: (id: number) => void }) {
  return (
    <>
      {nodes.map((n) => {
        const shut = collapsed.has(n.id);
        const total = n.pages.length;
        return (
          <div key={n.id} role="treeitem" aria-expanded={!shut}>
            <div
              role="button"
              className="sg-row"
              style={{ "--depth": depth } as React.CSSProperties}
              title={n.smart ? `${n.name}, intelligenter Ordner: ${n.rule_text}` : n.name}
              onClick={() => toggle(n.id)}
            >
              <CaretRight size={10} weight="bold" aria-hidden="true" style={{ flex: "none", color: "var(--ink-muted)", transform: shut ? undefined : "rotate(90deg)" }} />
              <span className="label" style={{ fontWeight: 600, fontStyle: n.smart ? "italic" : undefined }}>{n.name}</span>
              <span className="end">{total}</span>
            </div>
            {!shut && (
              <>
                <FolderRows nodes={n.children} depth={depth + 1} onMenu={onMenu} toggle={toggle} />
                {n.pages.map((p) => <PageRow key={p.num} num={p.num} title={p.title} depth={depth + 1} missing={p.missing} onMenu={onMenu} />)}
              </>
            )}
          </div>
        );
      })}
    </>
  );
}
