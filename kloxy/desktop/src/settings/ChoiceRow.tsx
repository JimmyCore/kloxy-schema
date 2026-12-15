import { Row } from "../project/PageDialogs";
import { Seg } from "./controls";
import type { ChoiceSetting } from "./ipc";

export function ChoiceRow<T extends string>({ setting, value, onChange }: { setting: ChoiceSetting<T>; value: T; onChange: (value: T) => void }) {
  return (
    <Row label={setting.label}>
      <div title={setting.help}>
        <Seg label={setting.label} options={setting.options} value={value} onChange={onChange} />
      </div>
    </Row>
  );
}
