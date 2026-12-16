import { useUi } from "../../state";
import { PANELS } from "./index";
import { OnTop } from "./layer";
import { layers } from "./stack";

/** Draws the open windows: the one on top last; the ones below stay mounted and visible, but take no input. */
export function PanelHost() {
  const panel = useUi((s) => s.panel);
  const panelStack = useUi((s) => s.panelStack);
  const open = layers({ panel, panelStack });
  return (
    <>
      {open.map((name, i) => {
        const C = PANELS[name];
        const top = i === open.length - 1;
        return C ? (
          <OnTop.Provider key={name} value={top}>
            <div className="sg-panel-layer" inert={!top}>
              <C />
            </div>
          </OnTop.Provider>
        ) : null;
      })}
    </>
  );
}
