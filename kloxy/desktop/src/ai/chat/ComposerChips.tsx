// Chips above the input: the selection that goes along, messages waiting in the queue, and attached files.

import { Warning, X } from "@phosphor-icons/react";
import { store, view } from "../../state";
import type { ChatFile } from "../ipc_chat";

/** Selection and queued messages; shown only when there is something. */
export function QueueChips({ selCount, queue, onBack, onDrop }: { selCount: number; queue: string[]; onBack: (i: number) => void; onDrop: (i: number) => void }) {
  if (queue.length === 0 && selCount === 0) return null;
  return (
    <div className="ch-files">
      {selCount > 0 && (
        <span className="ch-chip" title="Die gewählten Geräte gehen als Bezug mit der Nachricht">
          <span className="name">Auswahl: {selCount} {selCount === 1 ? "Objekt" : "Objekte"}</span>
          <button type="button" aria-label="Auswahl aufheben" title="Auswahl aufheben" onClick={() => view.sheet?.setSelection([], store.get().page)}><X size={10} weight="bold" /></button>
        </span>
      )}
      {queue.map((q, i) => (
        <span key={`q${i}`} className="ch-chip is-queue" title={`Wartet, bis der Agent fertig ist:\n${q}\nKlick: zurück ins Eingabefeld`}>
          <span className="name" onClick={() => onBack(i)}>
            wartet: {q}
          </span>
          <button type="button" aria-label="Nicht senden" title="Nicht senden" onClick={() => onDrop(i)}><X size={10} weight="bold" /></button>
        </span>
      ))}
    </div>
  );
}

/** Files attached to the next message. */
export function FileChips({ files, onDetach }: { files: ChatFile[]; onDetach: (i: number) => void }) {
  if (files.length === 0) return null;
  return (
    <div className="ch-files">
      {files.map((f, i) => (
        <span key={`${f.name}-${i}`} className="ch-chip" title={f.note || f.name}>
          {f.note && <Warning size={11} aria-label="Hinweis" />}
          <span className="name">{f.name}</span>
          <span className="size">{f.size}</span>
          <button type="button" aria-label={`${f.name} entfernen`} title="Entfernen" onClick={() => onDetach(i)}><X size={10} weight="bold" /></button>
        </span>
      ))}
    </div>
  );
}
