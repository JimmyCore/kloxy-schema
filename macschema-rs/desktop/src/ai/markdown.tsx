// Antworttext mit der einfachen Auszeichnung, die die Modelle schreiben (wie `md_job` im alten Programm):
// **fett**, `Code`, Überschriften (#, ##, ###), Aufzählungen (- oder *). Adressen bleiben Text, ein nicht geschlossenes Zeichen bleibt, wie es ist.

import type { ReactNode } from "react";

/** Eine Zeile als Teile: Text, fett oder Code. */
function mdLine(raw: string): { bullet: boolean; indent: number; parts: { t: string; kind: "n" | "b" | "c" }[] } {
  const indent = raw.length - raw.trimStart().length;
  let line = raw.trimStart();
  let heading = false;
  for (const h of ["### ", "## ", "# "]) {
    if (line.startsWith(h)) {
      line = line.slice(h.length);
      heading = true;
      break;
    }
  }
  let bullet = false;
  if (line.startsWith("- ") || line.startsWith("* ")) {
    line = line.slice(2);
    bullet = true;
  }
  const parts: { t: string; kind: "n" | "b" | "c" }[] = [];
  let strong = heading;
  const segs = (line.match(/\*\*/g)?.length ?? 0) >= 2 ? line.split("**") : [line];
  segs.forEach((seg, si) => {
    if (si > 0) strong = !strong || heading;
    const pieces = (seg.match(/`/g)?.length ?? 0) >= 2 ? seg.split("`") : [seg];
    pieces.forEach((p, ci) => {
      if (p) parts.push({ t: p, kind: ci % 2 === 1 ? "c" : strong ? "b" : "n" });
    });
  });
  return { bullet, indent: Math.min(indent, 8), parts };
}

export function Rich({ text }: { text: string }) {
  const out: ReactNode[] = [];
  text.split("\n").forEach((raw, i) => {
    if (i > 0) out.push("\n");
    const l = mdLine(raw);
    const lead = `${" ".repeat(l.indent)}${l.bullet ? "•  " : ""}`;
    out.push(
      <span key={i}>
        {lead}
        {l.parts.map((p, k) => (p.kind === "b" ? <b key={k}>{p.t}</b> : p.kind === "c" ? <code key={k} className="sg-mono" style={{ fontSize: "0.92em" }}>{p.t}</code> : <span key={k}>{p.t}</span>))}
      </span>,
    );
  });
  return <>{out}</>;
}
