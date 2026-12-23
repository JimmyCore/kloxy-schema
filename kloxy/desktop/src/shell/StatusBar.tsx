// Statusleiste: Zeigerlage, Zeichenhilfen (Raster, Fangen, Fang-Spur), Linienmodus, Zoom und die Bereiche.
// Wie AutoCAD: ein Klick auf einen Schalter schaltet, der kleine Pfeil daneben (oder Rechtsklick) öffnet seine Einstellungen.

import { CaretDown, CheckCircle, FolderSimple, SidebarSimple, SquareHalfBottom, Warning, XCircle } from "@phosphor-icons/react";
import { CmdIcon } from "./icons";
import { useDock } from "../dock/store";
import { activeTab } from "../dock/model";
import { showTab } from "../dock/actions";
import { useEffect, useState, type ReactNode } from "react";
import { command, runCommand } from "../commands/registry";
import type { CheckState } from "../ipc";
import { useUi, view, type LineMode } from "../state";
import { GridControls, type GridPart } from "../settings/GridControls";
import { Seg } from "../settings/controls";
import { ProjectControls, useProjectState } from "../project/ProjectField";
import { fieldLabel, fieldTip, fieldWarns } from "../project/solutionLogic";

const MODES: { id: LineMode; label: string; tip: string }[] = [
  { id: "90", label: "90°", tip: "Rechtwinklig, ein Knick (Tab wechselt den Knick)" },
  { id: "auto", label: "Auto", tip: "Rechtwinklig um Geräte herum" },
  { id: "45", label: "45°", tip: "Waagrecht, senkrecht oder 45°" },
  { id: "frei", label: "Frei", tip: "Beliebiger Winkel" },
];

/** Was der Prüfablauf zuletzt fand, mit der Begründung, wenn ein rotes Tor übergangen wurde. */
function checkTip(c: CheckState): string {
  const n = c.counts;
  const found = `${n.error} Fehler, ${n.warning} Warnungen, ${n.info} Hinweise`;
  return `${c.pipeline}: ${found}${c.overridden ? `. Übergangen: ${c.overridden}` : ""}. Klick: noch einmal prüfen`;
}

type Pop = GridPart | "zoom" | "projekt" | null;

/** Einstellungen eines Felds über der Statusleiste, links am Feld ausgerichtet. Schliesst mit Esc und Klick daneben. */
function Popover({ anchor, title, onClose, children, width = 380 }: { anchor: DOMRect; title: string; onClose: () => void; children: ReactNode; width?: number }) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);
  const left = Math.max(8, Math.min(anchor.left, window.innerWidth - width - 8));
  return (
    <div style={{ position: "fixed", inset: 0, zIndex: 40 }} onMouseDown={onClose}>
      <div className="sg-menu sg-spop" role="dialog" aria-label={title} style={{ position: "fixed", left, bottom: window.innerHeight - anchor.top + 4, width, maxHeight: anchor.top - 12, overflowY: "auto", padding: 0 }} onMouseDown={(e) => e.stopPropagation()}>
        <div className="sg-dlg-body">
          <div className="sg-section">{title}</div>
          {children}
        </div>
      </div>
    </div>
  );
}

function ZoomControls({ close }: { close: () => void }) {
  const zoom = useUi((s) => s.zoom);
  const set = (z: number) => {
    view.sheet?.setZoom(z);
    close();
  };
  const levels = [0.5, 0.75, 1, 1.5, 2, 3];
  const cur = levels.find((z) => Math.abs(zoom - z) < 0.005) ?? -1;
  return (
    <>
      <div className="sg-check">
        <Seg<number> label="Massstab" value={cur} onChange={set} options={levels.map((z) => ({ value: z, label: String(Math.round(z * 100)) }))} />
        <span className="sg-unit">%</span>
      </div>
      <div style={{ marginTop: 6 }}>
        {[["view.fit", "Blattbreite"], ["view.zoomin", "Vergrössern"], ["view.zoomout", "Verkleinern"]].map(([id, label]) => (
          <button key={id} type="button" className="sg-mi" style={{ gridTemplateColumns: "1fr auto", padding: "5px var(--form-pad)" }} onClick={() => (runCommand(id), close())}>
            <span>{label}</span>
            <span className="sg-muted">{command(id).keys}</span>
          </button>
        ))}
      </div>
    </>
  );
}

/** Schalter mit Einstellungen: Hauptteil schaltet, Pfeil (oder Rechtsklick) öffnet die Einstellungen. */
function Toggle({ id, part, on, label, open, onOpen }: { id: string; part: GridPart; on: boolean; label: string; open: boolean; onOpen: (part: GridPart) => void }) {
  const keys = command(id).keys;
  return (
    <span className={`sg-ssplit${on ? " is-on" : ""}${open ? " is-open" : ""}`} data-sfield={part} role="group" aria-label={label}>
      <button
        type="button"
        className="sg-sbtn" aria-label={label}
        aria-pressed={on}
        title={`${label}${keys ? ` (${keys})` : ""}`}
        onClick={() => runCommand(id)}
        onContextMenu={(e) => {
          e.preventDefault();
          onOpen(part);
        }}
      >
        <CmdIcon id={id} size={14} />
        <span>{label}</span>
      </button>
      <button type="button" className="sg-sbtn sg-scaret" aria-haspopup="dialog" aria-expanded={open} aria-label={`${label} einstellen`} title={`${label} einstellen`} onClick={() => onOpen(part)}>
        <CaretDown size={10} weight="bold" />
      </button>
    </span>
  );
}

export function StatusBar() {
  const p = useUi((s) => s.pointer);
  const zoom = useUi((s) => s.zoom);
  const mode = useUi((s) => s.lineMode);
  const snap = useUi((s) => s.gridSnap);
  const grid = useUi((s) => s.showGrid);
  const track = useUi((s) => s.track);
  const left = useUi((s) => s.leftOpen);
  const right = useUi((s) => s.rightOpen);
  const bottom = useUi((s) => s.bottomOpen);
  const problems = useUi((s) => s.problems.length);
  const check = useUi((s) => s.check);
  const bottomTab = useDock((s) => activeTab(s, "bottom"));
  const findingsOpen = bottom && bottomTab === "pruefen";
  useUi((s) => s.ready);
  const [prj, reloadPrj] = useProjectState();
  const [pop, setPop] = useState<Pop>(null);
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const open = (which: Exclude<Pop, null>) => {
    if (pop === which) return setPop(null);
    const el = document.querySelector(`[data-sfield="${which}"]`);
    setAnchor(el ? el.getBoundingClientRect() : null);
    setPop(which);
  };
  const titles: Record<Exclude<Pop, null>, string> = { raster: "Raster", fang: "Fangen", spur: "Fang-Spur und Hilfslinien", zoom: "Zoom", projekt: prj?.name ? `Projekt ${prj.name}` : "Projekt" };
  return (
    <footer className="sg-status">
      <span className="sg-mono sg-muted sg-spos">{p ? `x ${Math.round(p.x)}  y ${Math.round(p.y)}` : "x –  y –"}</span>
      <span className="sg-mono sg-muted sg-spage">{p ? `Blatt ${p.page}` : ""}</span>
      <span style={{ flex: 1, minWidth: 0 }} />
      {prj?.open && (
        <>
          <button
            type="button"
            data-sfield="projekt"
            className={`sg-sbtn sg-sproj${pop === "projekt" ? " is-open" : ""}`}
            aria-haspopup="dialog"
            aria-expanded={pop === "projekt"}
            title={fieldTip(prj)}
            onClick={() => {
              if (pop !== "projekt") void reloadPrj();
              open("projekt");
            }}
          >
            {fieldWarns(prj) ? <Warning size={14} weight="bold" /> : <FolderSimple size={14} />}
            <span>{fieldLabel(prj)}</span>
          </button>
          <span className="sg-sep" style={{ height: 14 }} />
        </>
      )}
      {check && (
        <>
          <button type="button" className="sg-sbtn" aria-label="Prüfablauf noch einmal laufen lassen" title={checkTip(check)} onClick={() => runCommand("check.pipeline")}>
            {check.red ? <XCircle size={14} weight="bold" /> : <CheckCircle size={14} />}
            <span className="sg-check-caption">{check.red ? (check.overridden ? "Prüfung rot, übergangen" : "Prüfung rot") : "Prüfung grün"}</span>
          </button>
          <span className="sg-sep" style={{ height: 14 }} />
        </>
      )}
      <button
        type="button"
        className={`sg-sbtn sg-scount${findingsOpen ? " is-open" : ""}`}
        aria-expanded={findingsOpen}
        title="Befunde anzeigen"
        onClick={() => findingsOpen ? runCommand("view.bottom") : showTab("pruefen")}
      >
        {problems > 0 ? <Warning size={14} weight="bold" /> : <CheckCircle size={14} />}
        {problems === 1 ? "1 Befund" : `${problems} Befunde`}
      </button>
      <span className="sg-sep" style={{ height: 14 }} />
      <span className="sg-sgroup sg-aids" role="group" aria-label="Zeichenhilfen">
        <Toggle id="view.grid" part="raster" on={grid} label="Raster" open={pop === "raster"} onOpen={open} />
        <Toggle id="view.snap" part="fang" on={snap} label="Fangen" open={pop === "fang"} onOpen={open} />
        <Toggle id="view.track" part="spur" on={track} label="Fang-Spur" open={pop === "spur"} onOpen={open} />
      </span>
      <span className="sg-sep" style={{ height: 14 }} />
      <span className="sg-sgroup" role="radiogroup" aria-label="Linienmodus">
        {MODES.map((m) => (
          <button key={m.id} type="button" role="radio" aria-checked={m.id === mode} className={`sg-sbtn${m.id === mode ? " is-on" : ""}`} title={`Linienmodus ${m.label}: ${m.tip}`} onClick={() => runCommand(`linemode.${m.id}`)}>
            {m.label}
          </button>
        ))}
      </span>
      <span className="sg-sep" style={{ height: 14 }} />
      <button type="button" id="drawing-zoom" data-sfield="zoom" className={`sg-sbtn sg-mono${pop === "zoom" ? " is-open" : ""}`} style={{ minWidth: 64, justifyContent: "flex-end" }} aria-haspopup="dialog" aria-expanded={pop === "zoom"} title={`Zoom (${command("view.fit").keys ?? ""} Blattbreite) · ${navigator.language} · ${Math.round(window.devicePixelRatio * 100)} %`} onClick={() => open("zoom")}>
        {Math.round(zoom * 100)} % <CaretDown size={10} weight="bold" />
      </button>
      <span className="sg-sep" style={{ height: 14 }} />
      <span className="sg-sgroup">
        {([["view.left", left, "Linke Spalte"], ["view.bottom", bottom, "Unterer Bereich"], ["view.right", right, "Rechte Spalte"]] as const).map(([id, on, name]) => (
          <button key={id} type="button" className="sg-sbtn sg-sicon" aria-pressed={on} aria-label={`${name} ${on ? "einklappen" : "einblenden"}`} title={`${name} (${command(id).keys ?? ""})`} onClick={() => runCommand(id)}>
            {id === "view.bottom" ? <SquareHalfBottom size={15} weight={on ? "fill" : "regular"} /> : <SidebarSimple size={15} weight={on ? "fill" : "regular"} style={id === "view.right" ? { transform: "scaleX(-1)" } : undefined} />}
          </button>
        ))}
      </span>
      {pop && anchor && (
        <Popover anchor={anchor} title={titles[pop]} onClose={() => setPop(null)} width={Math.min(window.innerWidth - 16, pop === "zoom" ? 340 : 440)}>
          {pop === "zoom" ? <ZoomControls close={() => setPop(null)} /> : pop === "projekt" ? <ProjectControls st={prj} reload={reloadPrj} /> : <GridControls part={pop} />}
        </Popover>
      )}
    </footer>
  );
}
