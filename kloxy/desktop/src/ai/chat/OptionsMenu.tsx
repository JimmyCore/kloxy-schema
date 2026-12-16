import { Microphone, SlidersHorizontal } from "@phosphor-icons/react";
import { runCommand } from "../../commands/registry";
import type { ChatChoice, ChatOptions } from "../ipc_chat";
import { ChoicePicker, type Choice } from "../../design/ChoicePicker";
import { EFFORT_NAME, shortModel } from "./status";

export function effortLabel(value: string) {
  const name = EFFORT_NAME[value] ?? value;
  return name.charAt(0).toUpperCase() + name.slice(1);
}

export function OptionsMenu({ opts, onChoice, onVoice }: {
  opts: ChatOptions; onChoice: (p: Partial<ChatChoice>) => void; onVoice: () => void;
}) {
  const { choice, efforts, working } = opts;
  const inherited = efforts.includes(opts.agent_effort) ? effortLabel(opts.agent_effort) : "Standard";
  const models: Choice[] = [{
    id: "default", label: "Vom Agenten übernehmen", hint: shortModel(opts.agent_model),
    selected: !choice.model, pick: () => onChoice({ provider: "", model: "" }),
  }, ...opts.models.map(m => ({
    id: m.provider + "/" + m.model, label: shortModel(m.model), group: m.provider_name,
    hint: m.tier, search: m.model, selected: choice.model === m.model && choice.provider === m.provider,
    pick: () => onChoice({ provider: m.provider, model: m.model }),
  }))];
  return (
    <>
      <ChoicePicker className="ch-model" label="Modell" value={shortModel(opts.effective) || "Modell"}
        items={models} searchable disabled={working}
        footer={<>
          <button type="button" onClick={() => runCommand("ai.agents")}><SlidersHorizontal size={14} />Agenten</button>
          <button type="button" onClick={onVoice}><Microphone size={14} />Sprache</button>
        </>} />
      {efforts.length > 0 && (
        <ChoicePicker className="ch-effort" label="Denkstufe" disabled={working}
          value={efforts.includes(choice.effort) ? effortLabel(choice.effort) : inherited}
          items={["", ...efforts].map(level => ({
            id: level || "agent", label: level ? effortLabel(level) : "Vom Agenten übernehmen",
            hint: !level ? inherited : undefined, selected: level ? choice.effort === level : !efforts.includes(choice.effort),
            pick: () => onChoice({ effort: level }),
          }))} />
      )}
    </>
  );
}
