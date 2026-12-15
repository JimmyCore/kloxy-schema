// The result of a trial run: one line per step with what it found, a click opens the findings of the step, a click on a
// finding goes to the sheet.

import { Info, Warning, WarningOctagon } from "@phosphor-icons/react";
import { useState } from "react";
import type { NormFinding, Report, Severity, StepKind } from "../pipelineIpc";
import { reportName, resultText } from "../pipelineLogic";

const WORD: Record<Severity, string> = { error: "Fehler", warning: "Warnung", info: "Hinweis" };

function Sev({ s }: { s: Severity }) {
  const a = { size: 14, "aria-label": WORD[s], style: { flex: "none", color: s === "error" ? "var(--danger)" : "var(--ink)" } } as const;
  return s === "error" ? <WarningOctagon {...a} weight="fill" /> : s === "warning" ? <Warning {...a} /> : <Info {...a} />;
}

/** How many findings a step shows at most; the rest is counted in its line. */
const SHOWN = 200;

export function Results({ report, stale, kinds, onJump }: { report: Report; stale: boolean; kinds: StepKind[]; onJump: (f: NormFinding) => void }) {
  const [open, setOpen] = useState<number | null>(null);
  return (
    <div className={`pl-results${stale ? " is-stale" : ""}`} role="list" aria-label="Ergebnis je Schritt">
      {report.steps.map((r, i) => {
        const found = r.found ?? [];
        const can = found.length > 0;
        const label = reportName(r, kinds);
        return (
          <div key={i} role="listitem">
            <div className={`pl-res${open === i ? " is-open" : ""}${can ? " is-click" : ""}`} onClick={() => can && setOpen(open === i ? null : i)}>
              <span className="pl-res-name" title={label}>
                {label}
              </span>
              <span className="pl-res-text" title={resultText(r)}>
                {resultText(r)}
              </span>
              <span className="pl-res-ms">{r.ms} ms</span>
            </div>
            {open === i &&
              found.slice(0, SHOWN).map((f, k) => (
                <div key={k} className="pl-find" title={f.text} onClick={() => onJump(f)}>
                  <Sev s={f.severity} />
                  <span className="pl-find-text">{f.text}</span>
                  <span className="pl-find-page">{f.page > 0 ? `Blatt ${f.page}` : ""}</span>
                </div>
              ))}
            {open === i && found.length > SHOWN && <div className="pl-find-more">{found.length - SHOWN} weitere Befunde nicht gezeigt</div>}
          </div>
        );
      })}
      {report.steps.length === 0 && <div className="pl-empty">Der Ablauf hat keine Schritte</div>}
    </div>
  );
}
