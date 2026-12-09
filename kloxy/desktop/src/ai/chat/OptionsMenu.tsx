// Menu at the model name: model, effort and internet for this session; the voice setting below.

import { Check, Microphone } from "@phosphor-icons/react";
import type { ChatChoice, ChatOptions } from "../ipc_chat";
import { EFFORT_NAME } from "./status";

export function OptionsMenu({ opts, onChoice, onVoice, onClose }: { opts: ChatOptions; onChoice: (p: Partial<ChatChoice>) => void; onVoice: () => void; onClose: () => void }) {
  const locked = opts.working;
  const c = opts.choice;
  const multi = new Set(opts.models.map((m) => m.provider)).size > 1;
  const item = (key: string, checked: boolean, title: string, sub: string, pick: () => void) => (
    <div key={key} role="menuitemradio" aria-checked={checked} aria-disabled={locked} className={`sg-mi${checked ? " is-checked" : ""}`} onClick={() => { if (!locked) pick(); }}>
      {checked ? <Check size={16} /> : <span />}
      <div>
        {title}
        {sub && <small>{sub}</small>}
      </div>
      <span />
    </div>
  );
  return (
    <div className="sg-menu ch-menu" role="menu" onMouseDown={(e) => e.stopPropagation()}>
      {locked && <div className="sec">Der Agent arbeitet. Die Wahl gilt erst danach.</div>}
      <div className="sec">Modell</div>
      {item("agent", c.model === "", "Wie der Agent", opts.agent_model, () => onChoice({ provider: "", model: "" }))}
      {opts.models.map((m) =>
        item(`${m.provider}/${m.model}`, c.provider === m.provider && c.model === m.model, m.model, [multi ? m.provider_name : "", m.tier].filter(Boolean).join(" / "), () => onChoice({ provider: m.provider, model: m.model })),
      )}
      <div className="sec">Denkstufe</div>
      <div className="ch-efforts" role="radiogroup" aria-label="Denkstufe">
        {["", ...opts.efforts].map((e) => (
          <button key={e || "agent"} type="button" role="radio" aria-checked={c.effort === e} aria-disabled={locked} className={`sg-toggle${c.effort === e ? " is-on" : ""}`} title={e === "" ? `Wie der Agent${opts.agent_effort ? ` (${EFFORT_NAME[opts.agent_effort] ?? opts.agent_effort})` : ""}` : e} onClick={() => { if (!locked) onChoice({ effort: e }); }}>
            {e === "" ? "Agent" : (EFFORT_NAME[e] ?? e)}
          </button>
        ))}
      </div>
      <div className="sep" />
      <div role="menuitemcheckbox" aria-checked={opts.web.on} aria-disabled={!opts.web.available || locked} className={`sg-mi${opts.web.on ? " is-checked" : ""}`} onClick={() => { if (opts.web.available && !locked) onChoice({ web: opts.web.on ? false : null }); }}>
        {opts.web.on ? <Check size={16} /> : <span />}
        <div>
          Internet
          {opts.web.note && <small>{opts.web.note}</small>}
        </div>
        <span />
      </div>
      <div className="sep" />
      <div role="menuitem" className="sg-mi" onClick={() => { onClose(); onVoice(); }}>
        <Microphone size={16} />
        <div>Sprache …</div>
        <span />
      </div>
    </div>
  );
}
