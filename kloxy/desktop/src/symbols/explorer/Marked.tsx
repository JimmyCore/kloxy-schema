import { markSegments } from "../explorerState";
import { words } from "../explorerRows";

/** A name with the search words highlighted. */
export function Marked({ text, q }: { text: string; q: string }) {
  const ws = words(q);
  if (!ws.length) return <>{text}</>;
  let at = 0;
  const out = markSegments(text, ws).map((s) => {
    const key = at;
    at += s.text.length;
    return s.hit ? <mark key={key} className="se-hit">{s.text}</mark> : s.text;
  });
  return <>{out}</>;
}
