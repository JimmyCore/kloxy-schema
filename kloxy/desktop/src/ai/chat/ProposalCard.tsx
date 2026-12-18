// The AI proposal of a task as a card: counts, accept, discard, jump to the sheet.

import type { AiProposal } from "../../ipc";
import { view } from "../../state";

export function ProposalCard({ proposal, blocked, working, decide }: { proposal: AiProposal; blocked: number | null; working: boolean; decide: (accept: boolean, force?: boolean) => Promise<void> }) {
  const settings = proposal.settings ?? [];
  const drawing = proposal.new_objects + proposal.removed + proposal.modified > 0;
  return (
    <div className="sg-proposal">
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
        {blocked === proposal.session ? (
          <button type="button" className="sg-btn sg-btn--ai" disabled={working} title="Die Prüfung meldet neue Befunde; sie bleiben in der Prüfung stehen" onClick={() => void decide(true, true)}>Trotzdem übernehmen</button>
        ) : (
          <button type="button" className="sg-btn sg-btn--ai" disabled={working} onClick={() => void decide(true)}>Übernehmen</button>
        )}
        <button type="button" className="sg-btn" disabled={working} onClick={() => void decide(false)}>Verwerfen</button>
        <button type="button" className="sg-btn" title="Zum Blatt springen und den Bereich des Vorschlags markieren" onClick={() => void view.sheet?.focusProposal(proposal.page, proposal.new)}>Im Blatt zeigen</button>
      </div>
    </div>
  );
}
