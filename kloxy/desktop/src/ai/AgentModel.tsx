import type { Agent, AgentsOverview, Tier } from "./ipc_agents";
import { ChoicePicker, type Choice } from "../design/ChoicePicker";
import { effortLabel } from "./chat/OptionsMenu";
import { shortModel } from "./chat/status";

const tiers: [Tier, string][] = [["Fast", "Schnell"], ["Balanced", "Ausgewogen"], ["Strong", "Stark"]];

export function AgentModel({ agent, overview, edit }: {
  agent: Agent; overview: AgentsOverview; edit: (patch: Partial<Agent>) => void;
}) {
  const selected = agent.provider || overview.default_provider;
  const provider = overview.providers.find(p => p.id === selected);
  const choices = overview.providers.filter(p => p.enabled);
  const levels = provider?.efforts ?? [];
  const assigned = agent.tier ?? "Strong";
  const tierIndex = tiers.findIndex(([tier]) => assigned === tier);
  const effective = agent.model || provider?.tiers[tierIndex];
  const models: Choice[] = tiers.flatMap(([tier, label], index) => {
    const model = provider?.tiers[index];
    if (!model && agent.provider) return [];
    return [{
      id: tier, label, group: "Automatisch nach Klasse", hint: model ? shortModel(model) : "Nicht zugeordnet",
      selected: !agent.model && assigned === tier, pick: () => edit({ tier, model: "" }),
    }];
  });
  for (const model of provider?.models ?? []) {
    models.push({ id: "model-" + model, label: shortModel(model), group: "Festes Modell",
      search: model, selected: agent.model === model, pick: () => edit({ model, tier: null }) });
  }
  return (
    <div className="ap-form">
      <label>Anbieter
        <ChoicePicker label="Anbieter" value={agent.provider ? provider?.name ?? agent.provider : "Standardanbieter"}
          items={["", ...choices.map(p => p.id)].map(id => {
            const next = choices.find(p => p.id === (id || overview.default_provider));
            return {
              id: id || "auto", label: id ? next!.name : "Standardanbieter", hint: !id ? next?.name : undefined,
              selected: id === agent.provider, pick: () => edit({
                provider: id, model: next?.models.includes(agent.model) ? agent.model : "",
                effort: next?.efforts.includes(agent.effort) ? agent.effort : "",
              }),
            };
          })} />
      </label>
      <label>Modell
        <ChoicePicker label="Modell" searchable disabled={!provider?.enabled || !models.length}
          value={agent.model ? shortModel(agent.model) : tiers[tierIndex][1] + " · Automatisch"} items={models} />
      </label>
      {levels.length > 0 && <label>Denkstufe
        <ChoicePicker label="Denkstufe" value={agent.effort ? effortLabel(agent.effort) : "Standard des Modells"}
          items={["", ...levels].map(level => ({ id: level || "default", label: level ? effortLabel(level) : "Standard des Modells",
            selected: level === agent.effort, pick: () => edit({ effort: level }) }))} />
      </label>}
      <div className="ap-resolved">
        <span>Aktive Konfiguration</span>
        <strong>{provider?.enabled && effective ? provider.name + " · " + shortModel(effective) : "Kein Modell verfügbar"}</strong>
        {provider?.enabled && !levels.length && <span>Dieser Anschluss unterstützt keine Denkstufen.</span>}
      </div>
    </div>
  );
}
