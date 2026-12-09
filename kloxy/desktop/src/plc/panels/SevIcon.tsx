import { Info, Warning, WarningOctagon } from "@phosphor-icons/react";
import type { Severity } from "../ipc";

const SEV_LABEL: Record<Severity, string> = { fehler: "Fehler", warnung: "Warnung", hinweis: "Hinweis" };

export function SevIcon({ s }: { s: Severity | null }) {
  if (!s) return null;
  const a = { size: 14, "aria-label": SEV_LABEL[s] } as const;
  if (s === "fehler") return <WarningOctagon {...a} weight="fill" className="plc-icon-err" />;
  if (s === "warnung") return <Warning {...a} className="plc-icon" />;
  return <Info {...a} className="plc-icon" />;
}
