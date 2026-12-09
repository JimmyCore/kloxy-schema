import { useUi } from "../../state";
import { CheckTabCount, isCheckTab } from "../../check/CheckTabs";
import { needsYou } from "../../ai/TaskList";

function PagesCount() {
  const n = useUi((s) => s.pages.length);
  return <span className="count">{n}</span>;
}

function ProblemsCount() {
  const n = useUi((s) => s.problems.length);
  return n > 0 ? <span className="count">{n}</span> : null;
}

function WaitingCount() {
  const n = useUi((s) => s.ai?.tasks.filter((t) => t.parent == null && needsYou(t)).length ?? 0);
  return n > 0 ? <span className="count" title="Aufträge, die dich brauchen">{n}</span> : null;
}

/** Number behind the label of a tab (sheets, findings, waiting tasks). */
export function TabCount({ id }: { id: string }) {
  if (id === "blaetter") return <PagesCount />;
  if (id === "pruefen") return <ProblemsCount />;
  if (id === "auftraege") return <WaitingCount />;
  if (isCheckTab(id)) return <CheckTabCount id={id} />;
  return null;
}
