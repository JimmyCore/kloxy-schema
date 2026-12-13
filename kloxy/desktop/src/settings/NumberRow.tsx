import { useEffect, useId, useState } from "react";
import { Row } from "../project/PageDialogs";
import type { NumberSetting } from "./ipc";
import { parseSettingNumber } from "./settingsLogic";

const decimal = (value: number) => String(value).replace(".", ",");

interface Props {
  setting: NumberSetting;
  value: number;
  onChange: (value: number) => void;
  presetDetail?: (value: number) => string;
}

/** The same numeric editor is used in the settings window and the status bar. */
export function NumberRow({ setting, value, onChange, presetDetail }: Props) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState<string | null>(null);
  const [invalid, setInvalid] = useState(false);
  const errorId = useId();
  const automatic = setting.automatic;
  const isAutomatic = value === automatic?.value;
  const custom = editing || (!isAutomatic && !setting.presets.includes(value));
  const text = draft ?? (isAutomatic ? "" : decimal(value));
  const range = `${decimal(setting.min)} bis ${decimal(setting.max)} ${setting.unit}`;

  useEffect(() => {
    setDraft(null);
    setInvalid(false);
  }, [value]);

  function apply() {
    const number = parseSettingNumber(text, setting);
    setInvalid(number === null);
    if (number !== null && number !== value) onChange(number);
  }

  return (
    <div style={{ display: "contents" }} onBlur={(e) => {
      if (custom && draft !== null && !e.currentTarget.contains(e.relatedTarget)) apply();
    }}>
      <Row label={setting.label}>
        <select className="sg-input" aria-label={setting.label} title={setting.help}
          value={custom ? "custom" : value} onChange={(e) => {
            const selected = e.target.value;
            setEditing(selected === "custom");
            setDraft(null);
            setInvalid(false);
            if (selected !== "custom" && Number(selected) !== value) onChange(Number(selected));
          }}>
          {automatic && <option value={automatic.value}>{automatic.label}</option>}
          {setting.presets.map((n) => <option key={n} value={n}>{decimal(n)} {setting.unit}{presetDetail?.(n)}</option>)}
          <option value="custom">Eigener Wert …</option>
        </select>
      </Row>
      {custom && <Row label="Eigener Wert">
        <div className="sg-inline">
          <input className={`sg-input sg-mono${invalid ? " is-error" : ""}`} style={{ width: 80 }}
            inputMode="decimal" aria-label={`${setting.label} in ${setting.unit}`} title={range}
            aria-invalid={invalid} aria-describedby={invalid ? errorId : undefined} value={text}
            onChange={(e) => { setDraft(e.target.value); setInvalid(false); }}
            onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); apply(); } }} />
          <span className="sg-unit">{setting.unit}</span>
        </div>
      </Row>}
      {custom && invalid && <div className="sg-dlg-err" role="alert" id={errorId}>Zulässiger Bereich: {range}</div>}
    </div>
  );
}
