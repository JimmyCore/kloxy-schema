const labels: Record<string, string> = {
  assignment: "Zuordnung", assignments: "Zuordnungen", binding: "Punktzuordnung", point: "Datenpunkt", key: "Schlüssel",
  placement: "Platzierung", circuit: "Schaltung", source: "Quelle", links: "Verbindungen", forbidden: "Ausgeschlossene Ziele",
  bus: "Busgerät", address: "Adresse", channel: "Kanal", channels: "Kanäle", module: "Modul", device: "Gerät",
  signal: "Signal", at: "Position", page: "Blatt", pin: "Anschluss", tag: "Kennzeichen", symbol: "Symbol",
  label: "Beschriftung", labels: "Beschriftungen", element: "Element", kind: "Art", reference: "Quelle",
  medium: "Medium", switching: "Schaltzustand", energized: "Angezogen", aggregate: "Aggregat", terminals: "Klemmen",
};

export function EvidenceValue({ value }: { value: unknown }): React.ReactElement {
  if (value == null) return <>–</>;
  if (typeof value === "boolean") return <>{value ? "Ja" : "Nein"}</>;
  if (Array.isArray(value)) {
    if (!value.length) return <>Keine</>;
    if (value.every(x => typeof x !== "object")) return <>{value.join(" · ")}</>;
    return <ul>{value.map((item, index) => <li key={index}><EvidenceValue value={item} /></li>)}</ul>;
  }
  if (typeof value !== "object") return <>{String(value)}</>;
  return (
    <div style={{ paddingInlineStart: 8, overflowWrap: "anywhere" }}>
      {Object.entries(value).map(([key, item]) => (
        <div key={key}>
          <strong>{labels[key] ?? key}</strong>{" "}<EvidenceValue value={item} />
        </div>
      ))}
    </div>
  );
}
