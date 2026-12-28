import type { PlanningDecision } from "../ipcSession";

const views: Record<string, string> = {
  brief: "Konzept", principle: "Prinzip", electrical: "Elektro", hardware: "Hardware", workshop: "Werkstatt",
};
const steps: Record<string, string> = {
  intake: "Bestand, Umfang und gewünschte Pläne abgleichen.",
  unavailable: "Planungszugriff fehlt. Bestand und Zeichnung sind ungeprüft.",
  incomplete: "Quellen oder Leserechte fehlen. Bestand zuerst abgleichen.",
  stale: "Planung oder Zeichnung geändert. Vor dem Fortsetzen neu vergleichen.",
  oversize: "Zu viele Belege für die Übersicht. Vergleich auf eine Gruppe eingrenzen.",
  deferred: "Offene Entscheidungen sind zurückgestellt.",
  assess: "Zeichenfähigkeit in der Vorschau prüfen.",
};
function source(ref?: { document: string; version: string; location: string; author: string }) {
  return ref && [ref.document, ref.version, ref.location, ref.author].filter(Boolean).join(" · ");
}
const labels: Record<string, string> = {
  pump: "Pumpe", valve: "Ventil", fan: "Ventilator", damper: "Klappe", sensor: "Fühler",
  room_device: "Raumgerät", flow: "Volumenstrom", head: "Förderhöhe", wired: "Verdrahtet", bus: "Bus",
};
const describe = (key: string) => labels[key] ?? key;
const list = (keys: string[]) => keys.map(key => views[key] ?? key).join(" · ");

export function PlanningCard({ decision, onDraft }: { decision?: PlanningDecision | null; onDraft?: (text: string) => void }) {
  if (!decision) return null;
  const { next, available, screening, state } = decision;
  const field = next?.evidence.field;
  const choices = next?.evidence.choices ?? [];
  const citation = source(next?.evidence.source);
  return <section aria-label="Planungsentscheid" className="ch-decision">
    <strong>{next && next.object !== "scope" ? next.object : "Planung"} · Keine Freigabe</strong>
    <div role="status">{next?.action ?? steps[state]}</div>
    {next && <div>Betroffen: {list(next.targets)} {next.affected.length > 0 && "· " + next.affected.join(", ")}</div>}
    {!!available?.length && <div>Weiterplanen: {list(available)}</div>}
    {!!next?.evidence.missing?.length && <div>Fehlende Angaben: {next.evidence.missing.map(describe).join(", ")}</div>}
    {(citation || field || choices.length > 0 || !!screening?.candidates?.length) && <details>
      <summary>Quellen und Varianten</summary>
      {citation && <div>Quelle: {citation}</div>}
      {field && [field.selected, ...field.alternatives].map((reading, i) =>
        <div key={i}>{i ? "Abweichender Wert" : "Erfasst"}: {String(reading.value ?? "offen")} {reading.unit} · {source(reading.source)}</div>)}
      {field?.reason && <div>{field.reason}</div>}
      {choices.map(choice => <div key={choice.value}><strong>{describe(choice.value)}</strong> · {choice.consequence} · Ausschluss: {choice.reject_if}</div>)}
      {screening?.candidates?.map(({variant: {row}}) => <div key={row.article}>Variante zur Prüfung: {row.article} · {source(row.source)}</div>)}
    </details>}
    {!!next?.evidence.findings?.length && <details><summary>Abweichungen im Funktionspfad</summary>
      {next.evidence.findings.map((item, index) => <div key={index}>{item.object} · {item.action ??
        "Erwartet: " + describe(String(item.expected ?? item.expectedMedium ?? item.expectedRole ?? item.expectedRooms ?? "offen"))}
        {" · Vorhanden: " + (item.actual ?? item.listed ?? "nicht belegt")}</div>)}
    </details>}
    {onDraft && next && next.kind !== "scope" && <button className="sg-btn" type="button" onClick={() => onDraft("Bitte diese Frage zu " + next.object + " vorerst offen lassen. Was kann weiter geplant werden?")}>Zurückstellen vorbereiten</button>}
  </section>;
}
