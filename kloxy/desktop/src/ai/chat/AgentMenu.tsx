import { SlidersHorizontal } from "@phosphor-icons/react";
import { runCommand } from "../../commands/registry";
import type { AiAgent } from "../../ipc";
import { ChoicePicker } from "../../design/ChoicePicker";

export function AgentMenu({ agents, cur, onPick }: { agents: AiAgent[]; cur: AiAgent | undefined; onPick: (id: number) => void }) {
  return (
    <ChoicePicker className="ch-agent" label="Agent" value={cur?.name ?? "Agent"} searchable
      items={agents.map(a => ({
        id: String(a.id), label: a.name, selected: a.id === cur?.id, search: a.desc,
        hint: a.problem ? "Einrichtung prüfen" : a.desc, pick: () => onPick(a.id),
      }))}
      footer={<button type="button" onClick={() => runCommand("ai.agents")}><SlidersHorizontal size={14} />Agenten verwalten</button>} />
  );
}
