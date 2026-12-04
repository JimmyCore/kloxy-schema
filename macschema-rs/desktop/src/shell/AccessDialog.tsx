// KI-Zugang: Anbieter hinzufügen, Schlüssel einfügen und prüfen. Derselbe Baustein steht in Einstellungen › KI.

import { ProviderList } from "../ai/ProviderList";
import { store, useUi } from "../state";

export function AccessDialog() {
  const open = useUi((s) => s.dialog === "access");
  if (!open) return null;
  const close = () => store.set({ dialog: "" });
  return (
    <div style={{ position: "fixed", inset: 0, background: "var(--scrim, rgba(0,0,0,.45))", display: "grid", placeItems: "center", zIndex: 50 }} onMouseDown={close} onKeyDown={(e) => e.key === "Escape" && close()}>
      <div className="sg-pop" role="dialog" aria-label="KI-Zugang" style={{ width: 560, maxHeight: "86vh", overflow: "auto", padding: 0 }} onMouseDown={(e) => e.stopPropagation()}>
        <div className="sg-ins-head"><b>KI-Zugang</b><span className="what">Schlüssel liegen im Schlüsselbund von Windows.</span></div>
        <ProviderList />
        <div style={{ display: "flex", justifyContent: "flex-end", padding: "10px var(--form-pad)", borderTop: "1px solid var(--line)" }}>
          <button type="button" className="sg-btn sg-btn--secondary" onClick={close}>Schliessen</button>
        </div>
      </div>
    </div>
  );
}
