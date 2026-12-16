import { type RoleRow } from "../../symbols/ipc";
import { roleView } from "../checkLogic";
import { Thumb } from "../../shell/Ribbon";
import { Note, Section } from "../../project/projectUi";

/** Symbols per role: which symbol the terminal tool, field feeder, net, templates and parts bar place. */
const SIZES = [50, 100, 150, 200];

export function RoleTable({
  rows,
  roles,
  scales,
  onChange,
  onScale,
}: {
  rows: RoleRow[] | null;
  roles: Record<string, string>;
  scales: Record<string, number>;
  onChange: (key: string, id: string) => void;
  onScale: (key: string, percent: number) => void;
}) {
  if (!rows) return <Note>Wird gelesen …</Note>;
  const line: React.CSSProperties = { display: "grid", gridTemplateColumns: "28px 180px minmax(0, 1fr) 84px", gap: 8, alignItems: "center", padding: "0 var(--form-pad)" };
  const part = (principle: boolean) =>
    rows
      .filter((r) => r.principle === principle)
      .map((r) => {
        const { pick, shown, foreign } = roleView(r, roles);
        const label = (c: { id: string; name: string }) => `${c.name} (${c.id})`;
        return (
          <div key={r.key} style={line}>
            {shown ? <Thumb id={shown} size={24} /> : <span />}
            <span title={r.key}>{r.label}</span>
            <select className="sg-input" value={pick} aria-label={r.label} onChange={(e) => onChange(r.key, e.target.value)}>
              <option value="">{r.default ? `Vorgabe: ${label(r.default)}` : "Vorgabe: keines"}</option>
              {foreign && <option value={pick}>{pick}</option>}
              {r.choices.map((c) => (
                <option key={c.id} value={c.id}>{label(c)}</option>
              ))}
            </select>
            <select className="sg-input" value={scales[r.key] ?? 100} aria-label={`${r.label}, Grösse`} onChange={(e) => onScale(r.key, Number(e.target.value))}>
              {SIZES.map((p) => (
                <option key={p} value={p}>{`${p} %`}</option>
              ))}
            </select>
          </div>
        );
      });
  return (
    <>
      {part(false)}
      <Section>Symbole Prinzip</Section>
      {part(true)}
    </>
  );
}
