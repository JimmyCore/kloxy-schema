// Griffe am Rand des Blattbereichs, solange eine Spalte oder der untere Bereich eingeklappt ist: ein Klick klappt sie wieder auf.
// Sie liegen dort, wo der Bereich war (links, rechts, unten), damit man ihn nicht suchen muss, und nennen die Reiter, die dort
// vorne stehen (das Layout ist frei steckbar). Ein Bereich ohne Reiter hat keinen Griff.

import { CaretRight, CaretLeft } from "@phosphor-icons/react";
import { runCommand } from "../commands/registry";
import { activeTab, sideHasTabs, tabLabel } from "../dock/model";
import { useDock } from "../dock/store";
import { useUi } from "../state";

const base = { position: "absolute", zIndex: 6, display: "flex", alignItems: "center", gap: 6, background: "var(--surface-1)", color: "var(--ink)", border: "1px solid var(--line)", cursor: "pointer", font: "inherit", fontSize: 13, padding: 0 } as const;

const names = (a: (string | null)[]) => a.filter((x): x is string => !!x).map(tabLabel).join(" und ");

export function ExpandHandles() {
  const left = useUi((s) => s.leftOpen);
  const right = useUi((s) => s.rightOpen);
  const ws = useUi((s) => s.workspace);
  const hasLeft = useDock((s) => sideHasTabs(s, "left"));
  const hasRight = useDock((s) => sideHasTabs(s, "right"));
  const l1 = useDock((s) => activeTab(s, "left", ws));
  const l2 = useDock((s) => activeTab(s, "left2", ws));
  const r1 = useDock((s) => activeTab(s, "right", ws));
  const r2 = useDock((s) => activeTab(s, "right2", ws));
  const leftLabel = names([l1, l2]) || "Linke Spalte";
  const rightLabel = names([r1, r2]) || "Rechte Spalte";
  // unterer Bereich: öffnet der Zähler der Befunde in der Statusleiste (kein Knopf über dem Blatt)
  return (
    <>
      {!left && hasLeft && (
        <button type="button" className="sg-handle" aria-label={`${leftLabel} einblenden (Strg+B)`} title={`${leftLabel} einblenden (Strg+B)`} style={{ ...base, left: 0, top: 12, flexDirection: "column", width: 24, padding: "10px 0", borderLeft: 0, borderRadius: "0 6px 6px 0" }} onClick={() => runCommand("view.left")}>
          <CaretRight size={14} />
          <span style={{ writingMode: "vertical-rl" }}>{leftLabel}</span>
        </button>
      )}
      {!right && hasRight && (
        <button type="button" className="sg-handle" aria-label={`${rightLabel} einblenden (Strg+Umschalt+B)`} title={`${rightLabel} einblenden (Strg+Umschalt+B)`} style={{ ...base, right: 0, top: 12, flexDirection: "column", width: 24, padding: "10px 0", borderRight: 0, borderRadius: "6px 0 0 6px" }} onClick={() => runCommand("view.right")}>
          <CaretLeft size={14} />
          <span style={{ writingMode: "vertical-rl" }}>{rightLabel}</span>
        </button>
      )}
    </>
  );
}
