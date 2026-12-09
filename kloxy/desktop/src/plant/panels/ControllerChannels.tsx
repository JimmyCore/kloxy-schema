import type { ControllerInfo } from "../ipc_plant";
import { channelHint, channelLabel } from "../ioLogic";
import { openPanel } from "../../shell/panels/index";
import { setAssignPreset } from "./presets";

/** Channels of a controller: free or used (with the device). A free channel opens "Kanal zuweisen". */
export function Channels({ c }: { c: ControllerInfo }) {
  return (
    <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
      {c.channels.map((k) => (
        <button
          key={k.pin}
          type="button"
          className="sg-btn sg-btn--secondary sg-mono"
          style={k.used ? { background: "var(--surface-2)", color: "var(--ink-muted)", cursor: "default" } : undefined}
          title={channelHint(k)}
          onClick={() => {
            if (k.used) return;
            setAssignPreset({ ctrl: c.tag, pin: k.pin });
            openPanel("io.assign");
          }}
        >
          {channelLabel(k)}
        </button>
      ))}
    </div>
  );
}
