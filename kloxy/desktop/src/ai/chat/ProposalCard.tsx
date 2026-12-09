// The AI proposal of a task as a card: counts, accept, discard, jump to the sheet.

import type { AiProposal } from "../../ipc";
import { view } from "../../state";

export function ProposalCard({ proposal, blocked, working, decide }: { proposal: AiProposal; blocked: number | null; working: boolean; decide: (accept: boolean, force?: boolean) => Promise<void> }) {
  return (
    <div className="sg-proposal">
      <div className="head">Vorschlag für Blatt {proposal.page}</div>
      <ul>
        <li>{proposal.new_objects} neue Objekte</li>
        {proposal.removed > 0 && <li>{proposal.removed} gelöscht</li>}
        {proposal.modified > 0 && <li>{proposal.modified} geändert</li>}
      </ul>
      <div className="checks">Im Blatt grün. Übernehmen erst nach bestandener Prüfung.</div>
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
