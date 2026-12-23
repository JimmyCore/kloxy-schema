import { activateRow } from "../access";
import { Info, Warning, WarningOctagon } from "@phosphor-icons/react";
import type { Problem } from "../../ipc";
import { useUi, view } from "../../state";
import { openPanel } from "../panels/index";
import { Empty } from "./common";

const SEV_LABEL: Record<Problem["severity"], string> = { fehler: "Fehler", warnung: "Warnung", hinweis: "Hinweis" };

/** Findings with a shape: octagon = error, triangle = warning, i = hint. A click jumps to the place and selects the objects. */
export function ProblemList() {
  const problems = useUi((s) => s.problems);
  const ready = useUi((s) => s.pages.length > 0);
  if (!ready) return <Empty text="Kein Schema geöffnet." />;
  if (problems.length === 0) return <Empty text="Keine Befunde" />;
  const go = (p: Problem) => {
    if (p.page > 0) {
      view.sheet?.scrollToPage(p.page);
      if (p.objs.length) view.sheet?.setSelection(p.objs, p.page);
    }
  };
  return (
    <table id="project-findings" aria-label="Prüfbefunde" data-workspace-zone="" tabIndex={-1} className="sg-table">
      <thead>
        <tr><th style={{ width: 28 }} /><th>Befund</th><th style={{ width: 90 }}>Quelle</th><th style={{ width: 60 }}>Blatt</th></tr>
      </thead>
      <tbody>
        {problems.map((p, i) => {
          const a = { size: 14, "aria-label": SEV_LABEL[p.severity], style: { flex: "none", color: p.severity === "fehler" ? "var(--danger)" : "var(--ink)" } } as const;
          return (
            <tr key={i} id={`finding-${i}`} tabIndex={p.page > 0 || p.source === "Abgleich" ? 0 : undefined} onKeyDown={activateRow} style={{ cursor: p.page > 0 || p.source === "Abgleich" ? "pointer" : "default" }} title={p.source === "Abgleich" ? "Abgleich öffnen" : undefined} onClick={() => (p.source === "Abgleich" ? openPanel("pr.reconcile") : go(p))}>
              <td>{p.severity === "fehler" ? <WarningOctagon {...a} weight="fill" /> : p.severity === "warnung" ? <Warning {...a} /> : <Info {...a} />}</td>
              <td style={{ userSelect: "text" }}>{p.text}</td>
              <td className="sg-muted">{p.source}</td>
              <td className="mono sg-muted">{p.page > 0 ? p.page : "–"}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
