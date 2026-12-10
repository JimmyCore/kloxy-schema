// Settings category "KI": access, voice, new tasks, costs, notifications.

import { Row } from "../../project/PageDialogs";
import { Btn, Section } from "../../project/projectUi";
import { ProviderList } from "../../ai/ProviderList";
import { Check, Seg } from "../controls";
import type { Settings, SettingsPatch } from "../ipc";
import { allowAutoPatch, costLimit } from "../settingsLogic";

export function AiCategory({ s, change, onVoice }: { s: Settings; change: (p: SettingsPatch) => void; onVoice: () => void }) {
  return (
    <>
      <Section>Zugang</Section>
      <div className="pv-embed"><ProviderList /></div>
      <Section>Sprache</Section>
      <Row label="Sprachassistent">
        <Btn onClick={onVoice}>Sprache einrichten …</Btn>
      </Row>
      <Section>Neue Aufträge</Section>
      <Row label="Modus">
      <Seg
        label="Modus"
        value={s.tasks.mode}
        onChange={(v) => change({ tasks: { mode: v } })}
        options={[
          { value: "fragen", label: "Fragen" },
          { value: "planen", label: "Planen" },
          { value: "freigabe", label: "Mit Freigabe" },
          ...(s.tasks.allow_auto ? [{ value: "automatisch" as const, label: "Automatisch" }] : []),
        ]}
      />
      </Row>
      <Check checked={s.tasks.plan_multi} onChange={(v) => change({ tasks: { plan_multi: v } })} hint="Auch im Modus Mit Freigabe">Plan ab mehr als einem Blatt freigeben</Check>
      <Check checked={s.tasks.allow_auto} onChange={(v) => change({ tasks: allowAutoPatch(v, s.tasks.mode) })} hint="Übernimmt Vorschläge selbst, wenn das Prüf-Tor nichts meldet">Modus „Automatisch“ erlauben</Check>
      <Section>Kosten</Section>
      <Row label="Grenze je Auftrag">
        <div className="sg-inline">
          <input className="sg-input sg-mono" type="number" min={0} step={0.5} value={s.tasks.cost_limit} title="0 = keine Grenze" aria-label="Kostengrenze je Auftrag in Dollar" style={{ width: 80 }} onChange={(e) => change({ tasks: { cost_limit: costLimit(e.target.value) } })} />
          <span className="sg-unit">$</span>
        </div>
      </Row>
      <Row label="Grenze je Tag">
        <div className="sg-inline">
          <input className="sg-input sg-mono" type="number" min={0} step={1} value={s.tasks.day_limit} title="Über alle Aufträge; 0 = keine Grenze" aria-label="Tagesgrenze über alle Aufträge in Dollar" style={{ width: 80 }} onChange={(e) => change({ tasks: { day_limit: costLimit(e.target.value) } })} />
          <span className="sg-unit">$</span>
        </div>
      </Row>
      <Section>Melden</Section>
      <Check checked={s.tasks.notify} onChange={(v) => change({ tasks: { notify: v } })} hint="Wenn ein Auftrag fertig ist oder dich braucht und kloxy.ai nicht im Vordergrund ist">Windows-Benachrichtigung</Check>
    </>
  );
}
