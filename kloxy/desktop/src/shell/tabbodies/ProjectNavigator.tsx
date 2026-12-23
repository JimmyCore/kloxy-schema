import { Books, CaretDown, CaretRight, Cpu, FolderSimple, IdentificationCard, List, Table, Warning } from "@phosphor-icons/react";
import { useState, type ReactNode } from "react";
import { ChoicePicker } from "../../design/ChoicePicker";
import { runCommand } from "../../commands/registry";
import { showTab } from "../../dock/actions";
import { activeTab } from "../../dock/model";
import { useDock } from "../../dock/store";
import { useUi } from "../../state";
import type { PagesView } from "./pagesStorage";
import "./projectNavigator.css";

function Branch({ title, children, tools }: { title: string; children: ReactNode; tools?: ReactNode }) {
  const [open, setOpen] = useState(true);
  return (
    <section className="pn-branch">
      <div className="pn-head">
        <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} title={title}>
          {open ? <CaretDown size={12} /> : <CaretRight size={12} />}
          <span>{title}</span>
        </button>
        {tools}
      </div>
      <div hidden={!open}>{children}</div>
    </section>
  );
}

function ProjectLinks() {
  const count = useUi(s => s.problems.length);
  const bottom = useUi(s => s.bottomOpen);
  const panel = useDock(s => activeTab(s, "bottom"));
  const inspector = useDock(s => s.zones.left2?.includes("inspektor"));
  const library = useDock(s => activeTab(s, "left2") === "symbole");
  return (
    <>
      <Branch title="Bearbeiten">
        <button type="button" id="navigate-objects" className="pn-link" onClick={() => {
          showTab("inspektor");
          showTab("geraete", { focus: true });
        }}><List size={15} />Blattobjekte</button>
        <button type="button" id="navigate-decisions" className="pn-link" onClick={() => runCommand("proj.engineering")}><Table size={15} />Engineering</button>
        <button type="button" id="navigate-products" className="pn-link" onClick={() => runCommand("pr.catalog")}><Books size={15} />Produktkatalog</button>
        <button type="button" id="navigate-compare" className="pn-link" onClick={() => runCommand("rev.compare")}><List size={15} />Revisionen vergleichen</button>
      </Branch>
      <Branch title="Auswertungen">
        <button type="button" className="pn-link" onClick={() => runCommand("list.open.datenpunkte")}>
          <Table size={15} />Datenpunkte
        </button>
        <button type="button" className="pn-link" aria-current={bottom && panel === "sps-belegung"} onClick={() => showTab("sps-belegung")}>
          <Cpu size={15} />E/A-Belegung
        </button>
        <button type="button" className="pn-link" aria-current={bottom && panel === "pruefen"} onClick={() => showTab("pruefen")}>
          <Warning size={15} />Befunde{count > 0 && <span className="pn-count">{count}</span>}
        </button>
      </Branch>
      <div className="pn-library">
        <button type="button" className="pn-link" aria-current={library} onClick={() => showTab(library && inspector ? "inspektor" : "symbole", { focus: true })}>
          <Books size={15} />Bibliothek
        </button>
      </div>
    </>
  );
}

export function PageViewPicker({ mode, pick, icon = false }: {
  mode: PagesView; pick: (mode: PagesView) => void; icon?: boolean;
}) {
  return (
    <ChoicePicker compact className={icon ? "pn-view" : "sg-view-choice"} label="Ansicht der Blätter"
      value={mode === "ordner" ? "Ordner" : "Blattliste"}
      items={[
        { id: "liste", label: "Blattliste", selected: mode === "liste", pick: () => pick("liste") },
        { id: "ordner", label: "Ordner", selected: mode === "ordner", pick: () => pick("ordner") },
      ]}>
      {icon ? (mode === "ordner" ? <FolderSimple size={14} /> : <List size={14} />) : null}
    </ChoicePicker>
  );
}

/** The normal sheet list stays in the tree, including context menus and drag-to-reorder. */
export function ProjectNavigator({ single, mode, pick, children }: {
  single: boolean; mode: PagesView; pick: (mode: PagesView) => void; children: ReactNode;
}) {
  const name = useUi(s => s.docName);
  const picker = !single && <PageViewPicker icon mode={mode} pick={pick} />;
  return (
    <nav id="project-navigation" tabIndex={-1} data-workspace-zone="" className="pn" aria-label="Projektnavigation">
      <button type="button" className="pn-link" onClick={() => runCommand("proj.data")}>
        <IdentificationCard size={15} />Projektinformationen
      </button>
      <Branch title={name || "Blätter"} tools={picker}>
        <div className="pn-sheets">{children}</div>
      </Branch>
      <ProjectLinks />
    </nav>
  );
}
