// Das Prüftor: ein rotes Tor hält PDF, Drucken, Freigabe und das Zurückschreiben ins EWF-Projekt an. Der Kern meldet das
// mit einer Marke vor dem Text; die Oberfläche fragt dann nach der Begründung und führt den Schritt damit noch einmal aus.

import { store } from "../state";

/** Die Marke, mit der der Kern ein rotes Tor meldet. */
export const GATE_MARK = "[Prüftor] ";

/** Der Text ohne die Marke. */
export const plain = (message: string) => message.replace(GATE_MARK, "");

/** Öffnet den Dialog, der die Begründung verlangt; `again` führt den angehaltenen Schritt mit ihr aus. */
export function askGate(message: string, again: (reason: string) => Promise<void>) {
  store.set({ gate: { message: plain(message), again }, dialog: "gate" });
}

/** Führt `step` aus; hält ein rotes Tor ihn an, fragt der Dialog nach der Begründung und `step` läuft damit noch einmal. */
export async function gated(step: (reason?: string) => Promise<void>): Promise<void> {
  try {
    await step();
  } catch (e) {
    const text = String(e);
    if (!text.includes(GATE_MARK)) throw e;
    askGate(text, step);
  }
}
