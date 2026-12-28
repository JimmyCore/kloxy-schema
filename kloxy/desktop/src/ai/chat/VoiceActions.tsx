// In voice mode: what waits for you, done in one click (proposal of any task, questions, plans).

import type { AiSnapshot } from "../../ipc";
import { view } from "../../state";
import { needsYou } from "../TaskList";

export function VoiceActions({ ai, current, busy, blocked, decide, onOpenTask }: { current: number; busy: boolean; ai: AiSnapshot | null; blocked: string | null; decide: (accept: boolean, force?: boolean) => Promise<void>; onOpenTask: (id: number) => void }) {
  const prop = ai?.proposal ?? null;
  const waitingTasks = (ai?.tasks ?? []).filter((t) => t.parent == null && needsYou(t) && t.id !== prop?.session).slice(0, 3);
  if (!prop && !waitingTasks.length) return null;
  return (
    <>
      {prop && prop.session !== current && (
        <button type="button" className="sg-btn" onClick={() => onOpenTask(prop.session)}>
          Vorschlag von {prop.agent} prüfen
        </button>
      )}
      {prop && prop.session === current && (
        <div className="vv-act">
          <span className="t" title={`Vorschlag von ${prop.agent}`}>Vorschlag Blatt {prop.page}</span>
          <button type="button" className="sg-btn" onClick={() => void view.sheet?.focusProposal(prop.page, prop.new)}>Zeigen</button>
          {blocked === prop.revision ? (
            <button type="button" disabled={busy} className="sg-btn sg-btn--ai" title="Die Prüfung meldet neue Befunde; sie bleiben in der Prüfung stehen" onClick={() => void decide(true, true)}>Trotzdem übernehmen</button>
          ) : (
            <button type="button" disabled={busy} className="sg-btn sg-btn--ai" onClick={() => void decide(true)}>Übernehmen</button>
          )}
          <button type="button" disabled={busy} className="sg-btn" onClick={() => void decide(false)}>Verwerfen</button>
        </div>
      )}
      {waitingTasks.map((t) => (
        <div key={t.id} className="vv-act">
          <span className="t" title={t.title}>{t.title}: {t.need}</span>
          <button type="button" className="sg-btn" onClick={() => onOpenTask(t.id)}>Öffnen</button>
        </div>
      ))}
    </>
  );
}
