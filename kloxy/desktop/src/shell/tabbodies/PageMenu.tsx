import { useEffect, useState } from "react";
import { applyPages } from "../../commands/open";
import { structure, type SheetChoice } from "../../plant/ipc_structure";
import { store } from "../../state";
import { openPageProps, savePageTemplate } from "../../plant/StructurePanels";
import { openSheetTab, openWindowAtCursor } from "../sheetTabs";
import { menuPosition } from "../panelsLogic";

const KIND_CHOICES: { id: SheetChoice; label: string }[] = [
  { id: "auto", label: "Blattart: Automatisch" },
  { id: "elektro", label: "Blattart: Elektro" },
  { id: "prinzip", label: "Blattart: Prinzip" },
];

/** Small menu for a row of the sheet list (right click): open in a new tab, properties, sheet kind, move, template, remove. */
export function PageMenu({ at, onClose }: { at: { x: number; y: number; num: number }; onClose: () => void }) {
  const [kind, setKind] = useState<SheetChoice | null>(null);
  useEffect(() => {
    let alive = true;
    void structure.pageProps(at.num).then((p) => alive && setKind(p?.kind ?? null)).catch(() => undefined);
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => {
      alive = false;
      window.removeEventListener("keydown", key);
    };
  }, [at.num]);
  const item = (label: string, onClick: () => void, opts?: { checked?: boolean; danger?: boolean }) => (
    <div key={label} role="menuitem" className={`sg-mi${opts?.checked ? " is-checked" : ""}`} style={{ gridTemplateColumns: "16px 1fr", color: opts?.danger ? "var(--danger)" : undefined }} onClick={() => { onClose(); onClick(); }}>
      <span aria-hidden="true">{opts?.checked ? "✓" : ""}</span>
      <span>{label}</span>
    </div>
  );
  const setKindTo = (k: SheetChoice) =>
    void structure
      .sheetKindSet(at.num, k)
      .then((o) => applyPages(o.info, 0, o.message))
      .catch((e) => store.set({ message: String(e) }));
  const { left, top } = menuPosition(at.x, at.y, { w: window.innerWidth, h: window.innerHeight });
  return (
    <div style={{ position: "fixed", inset: 0, zIndex: 40 }} onMouseDown={onClose} onContextMenu={(e) => { e.preventDefault(); onClose(); }}>
      <div className="sg-menu" role="menu" aria-label={`Blatt ${at.num}`} style={{ position: "fixed", left, top, width: 236 }} onMouseDown={(e) => e.stopPropagation()}>
        <div className="sg-group"><span>Blatt {at.num}</span></div>
        {item("In neuem Tab öffnen", () => openSheetTab(at.num))}
        {item("In neuem Fenster öffnen", () => void openWindowAtCursor(at.num))}
        {item("Eigenschaften und Umbenennen …", () => openPageProps(at.num))}
        {KIND_CHOICES.map((k) => item(k.label, () => setKindTo(k.id), { checked: kind === k.id }))}
        {item("Verschieben …", () => store.set({ dialog: "page-move", dialogPage: at.num }))}
        {item("Formular wechseln …", () => store.set({ dialog: "page-form", dialogPage: at.num }))}
        {item("Als Blattvorlage sichern …", () => void savePageTemplate(at.num))}
        {item("Entfernen …", () => store.set({ dialog: "page-remove", dialogPage: at.num }), { danger: true })}
      </div>
    </div>
  );
}

export type MenuAt = { x: number; y: number; num: number };
