import { Row } from "../project/dialogs/common";
import type { ChoiceSetting } from "./ipc";

export function InheritedChoice<T extends string>({ setting, value, onChange, disabled, inherited }: {
  setting: ChoiceSetting<T>;
  value: T | null;
  onChange: (value: T | null) => void;
  disabled?: boolean;
  inherited: string;
}) {
  return (
    <Row label={setting.label}>
      <select className="sg-input" value={value ?? ""} disabled={disabled} aria-label={setting.label} title={setting.help}
        onChange={(e) => onChange(setting.options.find((o) => o.value === e.target.value)?.value ?? null)}>
        <option value="">{inherited}</option>
        {setting.options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
      </select>
    </Row>
  );
}
