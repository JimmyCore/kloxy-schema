import type { SymFinding } from "../../catalog/ipc";

/** Result of the check on saving: errors red, hints grey. */
export function Findings({ list }: { list: SymFinding[] }) {
  if (!list.length) return null;
  return (
    <div style={{ display: "grid", gap: 4 }} role="status" aria-label="Prüfung">
      {list.map((f, i) => (
        <div key={i} style={{ color: f.error ? "var(--danger)" : "var(--ink-muted)", lineHeight: "16px" }}>{f.text}</div>
      ))}
    </div>
  );
}
