import { EvidenceValue } from "./EvidenceValue";
// The AI proposal of a task as a card: counts, accept, discard, jump to the sheet.

import { useState } from "react";
import { syncAi } from "../sync";
import { core, type AiProposal } from "../../ipc";
import { view } from "../../state";

export function ProposalCard({ proposal, blocked, working, decide }: { proposal: AiProposal; blocked: string | null; working: boolean; decide: (accept: boolean, force?: boolean) => Promise<void> }) {
  const [repairing, setRepairing] = useState(false);
  const [error, setError] = useState("");
  const busy = working || repairing;
  const repair = async (reference: string) => {
    setRepairing(true);
    setError("");
    try {
      await core.aiRepairProposal(proposal.revision, reference);
    } catch (e) {
      setError(String(e));
    } finally {
      setRepairing(false);
      void syncAi();
    }
  };
  const settings = proposal.settings ?? [];
  const drawing = proposal.new_objects + proposal.removed + proposal.modified > 0;
  return (
    <div className="sg-proposal">
      {!!proposal.findings?.length && (
        <details>
          <summary>Prüfnachweise ({proposal.findings.length})</summary>
          {proposal.findings.map((f, i) => (
            <details key={i}>
              <summary>{f.status === "verified" ? "Geprüft" : f.status === "failed" ? "Fehlerhaft" : "Ungeprüft"} · {f.reference}</summary>
              <div>{f.objects.join(" · ")}</div>
              {f.reasons.map((reason, j) => <p key={j}>{reason}</p>)}
              <div style={{ overflowWrap: "anywhere" }}>Soll <EvidenceValue value={f.expected} /></div>
              <div style={{ overflowWrap: "anywhere" }}>Ist {f.observed == null ? "Nachweis fehlt" : <EvidenceValue value={f.observed} />}</div>
              {f.action === "request_repair" && (
                <button type="button" className="sg-btn" disabled={busy} onClick={() => void repair(f.reference)}>
                  Im Vorschlag korrigieren
                </button>
              )}
              {f.action === "review" && <p>Manuell prüfen</p>}
            </details>
          ))}
        </details>
      )}
      {error && <p role="alert">{error}</p>}
      <div className="head">{settings.length ? "Projekteinstellungen prüfen" : `Vorschlag für Blatt ${proposal.page}`}</div>
      <ul>
        {settings.map(change => (
          <li key={change.key} style={{ overflowWrap: "anywhere" }}>
            <strong>{change.key}</strong><br />
            {JSON.stringify(change.previous)} → {JSON.stringify(change.value)}
          </li>
        ))}
        {(drawing || !settings.length) && <li>{proposal.new_objects} neue Objekte</li>}
        {proposal.removed > 0 && <li>{proposal.removed} gelöscht</li>}
        {proposal.modified > 0 && <li>{proposal.modified} geändert</li>}
      </ul>
      <div className="checks">{settings.length ? "Gilt nur für dieses Projekt. Übernahme erfordert deine Bestätigung." : "Im Blatt grün. Übernehmen erst nach bestandener Prüfung."}</div>
      <div className="acts">
        {blocked === proposal.revision ? (
          <button type="button" className="sg-btn sg-btn--ai" disabled={busy} title="Die Prüfung meldet neue Befunde; sie bleiben in der Prüfung stehen" onClick={() => void decide(true, true)}>Trotzdem übernehmen</button>
        ) : (
          <button type="button" className="sg-btn sg-btn--ai" disabled={busy} onClick={() => void decide(true)}>Übernehmen</button>
        )}
        <button type="button" className="sg-btn" disabled={busy} onClick={() => void decide(false)}>Verwerfen</button>
        <button type="button" className="sg-btn" title="Zum Blatt springen und den Bereich des Vorschlags markieren" onClick={() => void view.sheet?.focusProposal(proposal.page, proposal.new)}>Im Blatt zeigen</button>
      </div>
    </div>
  );
}
