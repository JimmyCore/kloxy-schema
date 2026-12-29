import { useLayoutEffect, useRef, useState } from "react";
import { Warning } from "@phosphor-icons/react";
import { syncAi } from "../sync";
import { core, type AiProposal } from "../../ipc";
import { view } from "../../state";
import { EvidenceValue } from "./EvidenceValue";
import { proposalReview } from "./proposalReview";

type Decide = (accept: boolean, force?: boolean) => Promise<void>;

// The parent is keyed by revision. Replacing a proposal also closes its confirmation.
function OverrideDialog({ title, close, decide }: { title: string; close: () => void; decide: Decide }) {
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const el = ref.current!;
    el.showModal();
    el.querySelector("button")?.focus();
    return () => el.close();
  }, []);
  return (
    <dialog ref={ref} className="proposal-confirm" role="dialog" aria-labelledby="override-title"
      aria-describedby="override-risk" onCancel={close} onKeyDown={e => e.stopPropagation()}>
      <h2 id="override-title">Trotz offener Befunde übernehmen?</h2>
      <p>{title}</p>
      <p id="override-risk">Die Befunde bleiben offen. Die Übernahme gilt nicht als geprüfte Freigabe.</p>
      <div>
        <button type="button" className="sg-btn sg-btn--secondary" onClick={close}>Abbrechen</button>
        <button type="button" className="sg-btn proposal-force" onClick={() => { close(); void decide(true, true); }}>Trotzdem übernehmen</button>
      </div>
    </dialog>
  );
}

export function ProposalCard({ proposal, blocked, working, decide }: { proposal: AiProposal; blocked: string | null; working: boolean; decide: Decide }) {
  const [repairing, setRepairing] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [error, setError] = useState("");
  const busy = working || repairing;
  const locked = blocked === proposal.revision;
  const { settings, drawing, attention, findings, summary } = proposalReview(proposal);
  const title = drawing ? "Vorschlag für Blatt " + proposal.page : "Projekteinstellungen";
  useLayoutEffect(() => {
    if (!locked || busy) setConfirm(false);
  }, [locked, busy]);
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
  return (
    <section className="sg-proposal" aria-label={title} aria-busy={busy}>
      <div className="head">{title}</div>
      {drawing && <div className="proposal-counts">
        <span>{proposal.new_objects} neu</span>
        <span>{proposal.modified} geändert</span>
        <span>{proposal.removed} gelöscht</span>
      </div>}
      {settings.length > 0 && <div className="proposal-settings">
        {settings.map(change => (
          <div key={change.key}>
            <strong>{change.key}</strong>
            <div>Bisher <EvidenceValue value={change.previous} /></div>
            <div>Neu <EvidenceValue value={change.value} /></div>
          </div>
        ))}
        <small>Gilt nur für dieses Projekt.</small>
      </div>}
      {locked && <div className="proposal-warning"><Warning size={16} aria-hidden="true" />Prüfung blockiert die Übernahme.</div>}
      {findings.length > 0 && (
        <details className="proposal-evidence">
          <summary className={attention ? "needs-review" : ""} aria-label={"Prüfnachweise · " + summary}>Prüfung · {summary}</summary>
          {findings.map((f, i) => (
            <details key={i}>
              <summary>{f.status === "verified" ? "Geprüft" : f.status === "failed" ? "Fehlerhaft" : "Ungeprüft"} · {f.reference}</summary>
              <div>{f.objects.join(" · ")}</div>
              {f.reasons.map((reason, j) => <p key={j}>{reason}</p>)}
              <div>Soll <EvidenceValue value={f.expected} /></div>
              <div>Ist {f.observed == null ? "Nachweis fehlt" : <EvidenceValue value={f.observed} />}</div>
              {f.action === "request_repair" && (
                <button type="button" className="sg-btn sg-btn--secondary" disabled={busy} onClick={() => void repair(f.reference)}>
                  Im Vorschlag korrigieren
                </button>
              )}
              {f.action === "review" && <p>Manuell prüfen</p>}
            </details>
          ))}
        </details>
      )}
      {error && <p role="alert">{error}</p>}
      <div className="acts">
        {locked ? (
          <button type="button" className="sg-btn proposal-force" disabled={busy} aria-haspopup="dialog" onClick={() => setConfirm(true)}>Trotzdem übernehmen …</button>
        ) : (
          <button type="button" className={"sg-btn " + (attention ? "sg-btn--secondary" : "sg-btn--ai")} disabled={busy} onClick={() => void decide(true)}>Übernehmen</button>
        )}
        {drawing && <button type="button" className="sg-btn" title="Änderungen auf dem Blatt markieren" onClick={() => void view.sheet?.focusProposal(proposal.page, proposal.new)}>Im Blatt zeigen</button>}
        <button type="button" className="sg-btn proposal-discard" disabled={busy} onClick={() => void decide(false)}>Verwerfen</button>
      </div>
      {locked && confirm && !busy && <OverrideDialog title={title} close={() => setConfirm(false)} decide={decide} />}
    </section>
  );
}
