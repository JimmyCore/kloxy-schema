import { useState } from "react";
import { core } from "../../ipc";

type Request = "preview" | "list" | "cancel" | { development: { wanted: string } } |
  { save: { token: string } } | { match: { key: string } } | { delete: { id: string } };
interface Result {
  ids: string[];
  matches?: string[];
  preview?: { token: string; aliases: number[] };
}

export function PointExamples({ session, disabled }: { session: number; disabled: boolean }) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<Result>();
  const [message, setMessage] = useState("");
  async function run(request: Request, success = "") {
    setBusy(true);
    setMessage("");
    setResult(undefined);
    try {
      setResult(JSON.parse(await core.aiPointExamples(session, JSON.stringify(request))));
      setMessage(success);
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(false);
    }
  }
  const preview = result?.preview;
  return <details>
    <summary>Geprüfte Punktkorrekturen</summary>
    <fieldset disabled={disabled || busy}>
      <p>Nur für Entwicklungsfälle. Keine Blindprüfungen. Beispiele bleiben lokal in diesem Projekt.</p>
      <label>Punktschlüssel
        <input value={key} onChange={e => { setKey(e.target.value); setResult(undefined); setMessage(""); }} />
      </label>
      <button type="button" className="sg-btn" disabled={!key.trim()}
        onClick={() => void run({ match: { key: key.trim() } })}>Passende Beispiele suchen</button>
      {result?.matches && <p>{result.matches.length
        ? "Gleiche Geräterolle, Signalart und Bausteinversion. Beim Umbenennen das gewünschte Ziel am ursprünglichen Punkt prüfen. Es wird nichts automatisch geändert."
        : "Kein kompatibles Beispiel."}</p>}
      <details>
        <summary>Entwicklungsfall erfassen</summary>
        <p>Vor dem Vorschlag den gewünschten neuen Schlüssel eintragen. Danach den Punkt korrigieren und die Vorschau prüfen.</p>
        <button type="button" disabled={!key.trim()} className="sg-btn"
          onClick={() => void run({ development: { wanted: key.trim() } }, "Erfassung aktiv. Noch nichts gespeichert.")}>Erfassung starten</button>
        <button type="button" className="sg-btn" onClick={() => void run("cancel", "Erfassung beendet.")}>Abbrechen</button>
        <button type="button" className="sg-btn" onClick={() => void run("preview")}>Vorschau prüfen</button>
        {preview && <>
          <p>Ausgang P{preview.aliases[0]} · Vorschlag P{preview.aliases[2]} · Korrektur P{preview.aliases[4]} · Ziel P{preview.aliases[1]}</p>
          <button type="button" className="sg-btn" onClick={() => void run({ save: { token: preview.token } }, "Lokal gespeichert.")}>Geprüft und lokal speichern</button>
        </>}
      </details>
      <button type="button" className="sg-btn" onClick={() => void run("list")}>Lokale Beispiele anzeigen</button>
      {result?.ids.map(id => <div key={id}>
        {result.matches?.includes(id) ? "Passend" : "Beispiel"} · {id}
        <button type="button" className="sg-btn" onClick={() => void run({ delete: { id } }, "Gelöscht.")}>Löschen</button>
      </div>)}
      <p role="status">{message}</p>
    </fieldset>
  </details>;
}
