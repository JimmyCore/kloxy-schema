import { useUi } from "../../state";
import { PANELS } from "./index";

/** Zeigt das gerade geöffnete eigene Fenster. */
export function PanelHost() {
  const name = useUi((s) => s.panel);
  const C = name ? PANELS[name] : undefined;
  return C ? <C /> : null;
}
