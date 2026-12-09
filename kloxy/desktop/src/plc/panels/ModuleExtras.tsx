import type { ModuleView, StationView } from "../ipc";
import { portTerminals, settingArg, settingMissing } from "../plcLogic";
import { run } from "../store";
import { SevIcon } from "./SevIcon";

/** Settings of the module (switches, jumpers, add-on module, protocol) and communication ports with terminals. */
export function ModuleExtras({ st, slot, m }: { st: StationView; slot: number; m: ModuleView }) {
  if (m.settings.length === 0 && m.ports.length === 0) return null;
  const set = (key: string, value: string) => void run("plc.setting", settingArg(st.id, slot, key, value));
  return (
    <>
      {m.settings.map((x) => {
        const missing = settingMissing(x);
        return (
          <div key={x.key} className="plc-ch" title={[x.note, x.default ? `Vorgabe: ${x.default}` : ""].filter(Boolean).join("\n")}>
            <span className="use">{x.label}</span>
            {x.values.length > 0 ? (
              <select className="plc-select" style={{ width: 150 }} aria-label={x.label} value={x.value ?? ""} onChange={(e) => set(x.key, e.target.value)}>
                <option value="">{x.default ? `Vorgabe (${x.default})` : "–"}</option>
                {x.values.map((v) => (
                  <option key={v} value={v}>
                    {v}
                  </option>
                ))}
              </select>
            ) : (
              <input className="sg-input sg-mono" style={{ width: 70 }} aria-label={x.label} defaultValue={x.value ?? ""} onBlur={(e) => e.target.value !== (x.value ?? "") && set(x.key, e.target.value)} />
            )}
            <SevIcon s={missing ? "warnung" : null} />
          </div>
        );
      })}
      {m.ports.map((p) => (
        <div key={p.name} className="plc-ch" title={p.terminals.map((t) => `${t.id}: ${t.label}`).join("\n")}>
          <span className="name">{p.name}</span>
          <span className="use">
            {p.protocol}
            {p.logical && <span className="sg-muted"> ({p.logical})</span>}
          </span>
          <span className="sg-mono sg-muted" style={{ flex: "none" }}>
            {portTerminals(p)}
          </span>
        </div>
      ))}
    </>
  );
}
